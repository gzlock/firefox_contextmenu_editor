#Requires -Version 7
<#
.SYNOPSIS
  从 Mozilla hg 拉取多个 Firefox 版本的 contentAreaContextMenu 定义，导出各版本的菜单项清单。

.DESCRIPTION
  为什么不用 omni.ja：从 Firefox 160 左右开始，官方归档里 win64 只剩 .exe/.msi（没有 zip），
  本地化版没有可流式解包的产物；linux tar.xz 里虽然有 omni.ja，但单版本 92MB。
  而 omni.ja 里的 browser.xhtml 就是构建时把源码里的 #include 展开后的结果，
  所以直接取源码的 browser.xhtml + include 链，得到的菜单结构是等价的，单版本只有几十 KB。

  当前版本的精确文案仍然建议读本机 omni.ja（语言包最准），本脚本负责扫“历史版本的 id 覆盖面”。

.PARAMETER Versions
  版本号列表，如 158.0、161.0.1、162.0。会转成 hg tag FIREFOX_<版本>_RELEASE。

.PARAMETER Out
  输出根目录，默认 corpus。每个版本一个子目录，内含原始源码与 menu_ids.tsv。

.EXAMPLE
  pwsh -File tools\fetch_menu_ids.ps1
  pwsh -File tools\fetch_menu_ids.ps1 -Versions 150.0,155.0,160.0,162.0
#>
param(
    [string[]]$Versions = @("153.0", "155.0", "157.0", "158.0", "159.0", "160.0", "161.0", "161.0.1", "162.0"),
    [string]$Repo = "https://hg.mozilla.org/releases/mozilla-release/raw-file",
    [string]$Out = "corpus"
)

$ErrorActionPreference = "Stop"
$script:fetched = @{}

# -File 传参时逗号列表可能整串进来，这里统一拆开
$Versions = @($Versions | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })

function Get-RawFile {
    param([string]$Tag, [string]$RelPath, [string]$CacheRoot)

    $key = "$Tag|$RelPath"
    if ($script:fetched.ContainsKey($key)) { return $script:fetched[$key] }

    $dest = Join-Path $CacheRoot ($RelPath -replace '/', '\')
    $dir = Split-Path $dest -Parent
    if (-not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }

    if ((Test-Path $dest) -and (Get-Item $dest).Length -gt 0) {
        $script:fetched[$key] = $dest
        return $dest
    }

    $url = "$Repo/$Tag/$RelPath"
    $code = & curl.exe -sL --fail -o $dest -w "%{http_code}" $url 2>$null
    if ($code -ne "200") {
        if (Test-Path $dest) { Remove-Item $dest -Force }
        $script:fetched[$key] = $null
        return $null
    }
    $script:fetched[$key] = $dest
    return $dest
}

# 把相对 include 路径按所在目录解析成 repo 内的路径
function Resolve-RepoPath {
    param([string]$FromRel, [string]$IncludeRel)
    $baseDir = ($FromRel -split '/')[0..(($FromRel -split '/').Count - 2)] -join '/'
    $parts = New-Object System.Collections.Generic.List[string]
    foreach ($p in ($baseDir -split '/')) { if ($p) { $parts.Add($p) } }
    foreach ($p in ($IncludeRel -split '/')) {
        if ($p -eq "" -or $p -eq ".") { continue }
        elseif ($p -eq "..") { if ($parts.Count -gt 0) { $parts.RemoveAt($parts.Count - 1) } }
        else { $parts.Add($p) }
    }
    return ($parts -join '/')
}

# 递归拉取 include 链并把内容按顺序拼成一份完整 xhtml
# 同时按 Windows 构建求值 #ifdef/#ifndef/#else/#endif，避免把 macOS / NIGHTLY 分支的重复项也抓进来
function Expand-Includes {
    param(
        [string]$Tag,
        [string]$RelPath,
        [string]$CacheRoot,
        [int]$Depth = 0,
        [hashtable]$Defines = @{ XP_WIN = 1; MOZ_WIDGET_WIN = 1 }
    )

    if ($Depth -gt 5) { return "" }
    $file = Get-RawFile -Tag $Tag -RelPath $RelPath -CacheRoot $CacheRoot
    if (-not $file) { return "" }

    $text = [System.IO.File]::ReadAllText($file)
    $sb = New-Object System.Text.StringBuilder
    $stack = New-Object System.Collections.Generic.List[object]
    $active = $true

    foreach ($line in ($text -split "`r?`n")) {
        $t = $line.Trim()

        if ($t -match '^#(ifdef|ifndef)\s+(\w+)') {
            $kind = $Matches[1]
            $name = $Matches[2]
            $defined = $Defines.ContainsKey($name)
            $cond = if ($kind -eq 'ifdef') { $defined } else { -not $defined }
            $stack.Add([pscustomobject]@{ parent = $active; cond = ($active -and $cond); elseSeen = $false })
            $active = $stack[$stack.Count - 1].cond
            continue
        }
        if ($t -match '^#else\b') {
            if ($stack.Count -gt 0) {
                $top = $stack[$stack.Count - 1]
                $top.elseSeen = $true
                $active = $top.parent -and (-not $top.cond)
            }
            continue
        }
        if ($t -match '^#endif\b') {
            if ($stack.Count -gt 0) {
                $active = $stack[$stack.Count - 1].parent
                $stack.RemoveAt($stack.Count - 1)
            }
            continue
        }

        $m = [regex]::Match($line, '^\s*#include\s+(\S+)\s*$')
        if ($m.Success) {
            if (-not $active) { continue }
            $inc = Resolve-RepoPath -FromRel $RelPath -IncludeRel $m.Groups[1].Value
            [void]$sb.AppendLine((Expand-Includes -Tag $Tag -RelPath $inc -CacheRoot $CacheRoot -Depth ($Depth + 1) -Defines $Defines))
            continue
        }
        if ($t.StartsWith('#')) {
            # #filter / #expand / 注释行：丢弃
            continue
        }
        if ($active) { [void]$sb.AppendLine($line) }
    }
    return $sb.ToString()
}

# 在展开后的文本里截出 contentAreaContextMenu 整块
# 注意：菜单里存在自闭合的 <menupopup .../>（子菜单锚点），不能简单数开始标签
function Get-ContextMenuBlock {
    param([string]$Text)

    $text = [regex]::Replace($Text, '(?s)<!--.*?-->', '')
    $anchor = $text.IndexOf('id="contentAreaContextMenu"')
    if ($anchor -lt 0) { return $null }

    $start = $text.LastIndexOf('<menupopup', $anchor)
    if ($start -lt 0) { return $null }

    $depth = 0
    $i = $start
    while ($i -lt $text.Length) {
        $open = $text.IndexOf('<menupopup', $i)
        $close = $text.IndexOf('</menupopup>', $i)
        if ($close -lt 0) { return $null }

        if ($open -ge 0 -and $open -lt $close) {
            $gt = $text.IndexOf('>', $open)
            if ($gt -lt 0) { return $null }
            if ($text[$gt - 1] -ne '/') { $depth++ }   # 自闭合标签不入栈
            $i = $gt + 1
        }
        else {
            $depth--
            $i = $close + 12
            if ($depth -eq 0) { return $text.Substring($start, $i - $start) }
        }
    }
    return $null
}

function Get-MenuItems {
    param([string]$Block)

    $list = New-Object System.Collections.Generic.List[object]
    $order = 0
    foreach ($m in [regex]::Matches($Block, '(?s)<(menuitem|menu|menugroup|menuseparator)\b([^>]*)>')) {
        $kind = $m.Groups[1].Value
        $attrs = $m.Groups[2].Value
        $id = ([regex]::Match($attrs, 'id="([^"]+)"')).Groups[1].Value
        $l10n = ([regex]::Match($attrs, 'data-l10n-id="([^"]+)"')).Groups[1].Value
        $hidden = if ($attrs -match '\shidden(="true"|\s|$)') { "1" } else { "0" }
        if (-not $id) { $id = "(no-id)" }
        $order++
        $list.Add([pscustomobject]@{ order = $order; kind = $kind; id = $id; l10n = $l10n; hidden = $hidden })
    }
    return $list
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$summary = New-Object System.Collections.Generic.List[object]

foreach ($v in $Versions) {
    $tag = "FIREFOX_" + ($v -replace '\.', '_') + "_RELEASE"
    $cacheRoot = Join-Path $Out ("_src\" + $v)
    New-Item -ItemType Directory -Force -Path $cacheRoot | Out-Null

    Write-Host "[$v] tag=$tag" -NoNewline

    $entry = "browser/base/content/browser.xhtml"
    $probe = Get-RawFile -Tag $tag -RelPath $entry -CacheRoot $cacheRoot
    if (-not $probe) {
        Write-Host "  × tag 不存在或无 browser.xhtml，跳过" -ForegroundColor Yellow
        $summary.Add([pscustomobject]@{ version = $v; items = 0; note = "tag missing" })
        continue
    }

    $merged = Expand-Includes -Tag $tag -RelPath $entry -CacheRoot $cacheRoot
    $block = Get-ContextMenuBlock -Text $merged
    if (-not $block) {
        $anchor = if ($merged) { $merged.IndexOf('contentAreaContextMenu') } else { -1 }
        Write-Host ("  × 没找到 contentAreaContextMenu（合并文本 {0} 字节，anchor 位置 {1}）" -f @($merged).Length, $anchor) -ForegroundColor Yellow
        $summary.Add([pscustomobject]@{ version = $v; items = 0; note = "menu block not found" })
        continue
    }

    $items = Get-MenuItems -Block $block
    $verDir = Join-Path $Out $v
    New-Item -ItemType Directory -Force -Path $verDir | Out-Null
    $items | Export-Csv -Path (Join-Path $verDir "menu_ids.tsv") -Delimiter "`t" -NoTypeInformation -Encoding utf8

    Write-Host ("  {0} 项（其中分隔线 {1}）" -f $items.Count, ($items | Where-Object kind -eq 'menuseparator').Count)
    $summary.Add([pscustomobject]@{ version = $v; items = $items.Count; note = "ok" })
}

Write-Host ""
Write-Host "汇总：" -ForegroundColor Cyan
$summary | Format-Table -AutoSize | Out-String | Write-Host

# 跨版本对照矩阵：每个版本一份 id 集合，再按“最新版出现顺序 + 其余版本补漏”排布
$okVersions = @($summary | Where-Object { $_.note -eq "ok" } | ForEach-Object { $_.version })
if ($okVersions.Count -eq 0) { exit 0 }

$sets = @{}
$order = New-Object System.Collections.Generic.List[string]
foreach ($v in $okVersions) {
    $set = New-Object System.Collections.Generic.HashSet[string]
    foreach ($r in (Import-Csv (Join-Path $Out "$v\menu_ids.tsv") -Delimiter "`t")) {
        [void]$set.Add($r.id)
        if (-not $order.Contains($r.id)) { $order.Add($r.id) }
    }
    $sets[$v] = $set
}

$matrix = foreach ($id in $order) {
    $bits = foreach ($v in $okVersions) { if ($sets[$v].Contains($id)) { "1" } else { "0" } }
    [pscustomobject]@{
        id      = $id
        count   = ($bits | Where-Object { $_ -eq "1" }).Count
        present = ($bits -join "")
    }
}
$matrix | Export-Csv -Path (Join-Path $Out "matrix.tsv") -Delimiter "`t" -NoTypeInformation -Encoding utf8

$latest = $okVersions[-1]
$newInLatest = @($order | Where-Object { $id = $_; $okVersions.Count -eq 1 -or ($okVersions[0..($okVersions.Count - 2)] | ForEach-Object { $sets[$_].Contains($id) }) -notcontains $true })
Write-Host ("各版本 id 并集：{0} 个；矩阵已写入 {1}" -f $order.Count, (Join-Path $Out "matrix.tsv")) -ForegroundColor Cyan
Write-Host ("仅 {0} 才有的 id：{1} 个" -f $latest, $newInLatest.Count) -ForegroundColor Cyan
$newInLatest | ForEach-Object { "  + $_" }

# 在部分版本存在、但最新版没有的 id（升级后可能被删，需确认是否还要保留）
$goneInLatest = @($order | Where-Object { $id = $_; -not $sets[$latest].Contains($id) -and ($okVersions | Where-Object { $sets[$_].Contains($id) }).Count -gt 0 })
if ($goneInLatest.Count -gt 0) {
    Write-Host ("{0} 中已不存在、但旧版本有的 id：{1} 个" -f $latest, $goneInLatest.Count) -ForegroundColor Yellow
    $goneInLatest | ForEach-Object { "  - $_" }
}
