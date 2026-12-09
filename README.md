# Firefox 右键菜单编辑器

一个用 Rust + egui 写的小工具：按**场景**列出 Firefox 网页右键菜单的全部条目，
勾选＝保留，取消勾选＝隐藏。点“写入 Firefox”后自动往当前配置目录的
`chrome/userChrome.css` 里写一段可重复生成的 CSS（带起止标记，不会动你其它样式）。

- 目标版本：**Firefox 161.0.1**（2026-11-30 构建）
- 数据提取时间：2026-12-09
- 共收录 **154** 个菜单节点（含分隔线、子菜单容器），按 **12 个场景**归类

## 场景

| 场景 | 说明 |
| --- | --- |
| 页面 / 空白处 | 导航、另存页面、截图、查看源代码、发送到设备 |
| 链接 | 打开方式、另存链接、复制链接、发送链接到设备 |
| 图片 | 图像另存/复制/邮件、设为背景、图片信息 |
| 视频 | 播放控制、倍速、全屏、画中画、视频截图 |
| 音频 | 播放控制、另存/复制音频链接 |
| 选中文字 | 复制/搜索/翻译/AI、打印选中、复制指向选中部分的链接 |
| 输入框 / 可编辑区 | 撤销重做、剪贴、拼写检查 |
| 密码框 | 填写登录信息、建议强密码、Relay 马甲邮箱、管理密码 |
| iframe 框架 | 仅显示此框架、在新标签页/窗口打开、源代码 |
| PDF 文档 | pdf.js 自己的一套菜单项 |
| 查看源代码窗口 | 转到行、自动换行、高亮语法 |
| 开发者项 | 检查、检查无障碍属性 |

同一个 id 只维护一份勾选状态：在“链接”场景取消勾选，任何场景下它都不会再出现；
如果一项同时属于多个场景（例如 `context-copy` 同时属于“输入框”和“选中文字”），
在任一场景里勾选/取消，另一处会同步。

## 使用

1. 双击 `target\release\firefox-context-menu-editor.exe`（或 `cargo run --release`）。
2. 顶部确认“目标配置”是你要改的那个（`default-release` 通常排第一）。
3. 左侧选场景，中间点整行即可取消勾选（也可点左侧方框）；顶部搜索框可搜菜单名或 id。
4. 点“预览 CSS”检查生成内容，点“写入 Firefox”。
5. **完全退出 Firefox 再启动**（只关窗口不够）。

### 皮肤

右上角「皮肤」一栏有四枚带名字的胶囊按钮，点一下整套界面换色，选择会记在
`settings.json` 的 `theme` 字段里，下次启动保持：

| 皮肤 | 风格 |
| --- | --- |
| 午夜蓝 | 深色底 + 蓝强调（默认） |
| 纸白 | 米白底 + 纯白卡片，适合白天 |
| 石墨 | 中性深灰 + 橙色强调 |
| 薄荷 | 浅绿底 + 翠绿强调 |

皮肤只影响工具自身界面，和写进 Firefox 的那段 CSS 无关。

### 批量操作要二次确认

底部「全部显示」「全部隐藏」都是先弹确认框，写明影响多少项、后果是什么，
点「取消」或按 `Esc` 不产生任何改动。这样可以避免手滑把 154 项一次清空。

写入前会自动备份为 `userChrome.css.bak-<时间戳>`；再次写入只替换标记段：

```
/* ===== Firefox 右键菜单编辑器 BEGIN ===== */
...
/* ===== Firefox 右键菜单编辑器 END ===== */
```

勾选状态保存在 `%APPDATA%\firefox-context-menu-editor\settings.json`。

## 命令行

```bash
firefox-context-menu-editor.exe --dump        # 输出 场景/id/文案 对照表（TSV）
firefox-context-menu-editor.exe --selftest    # 校验 CSS 生成逻辑
```

## 数据从哪来

全部从本机安装的 Firefox 里直接解析，不是抄网上的旧教程：

1. `C:\Program Files\Mozilla Firefox\browser\omni.ja`
   → `chrome/browser/content/browser/browser.xhtml`
   里 `<menupopup id="contentAreaContextMenu">` 的完整 DOM 顺序、分隔线、默认 `hidden`。
2. 同包 `localization/zh-CN/**/*.ftl`（244 个文件）解析出每个
   `data-l10n-id` 的中文 `.label`，所以界面上显示的就是你菜单里看到的字。
3. `chrome/browser/content/browser/nsContextMenu.sys.mjs` 里
   `this.showItem("context-…", 条件)` 用来写每一项的“出现条件”说明。

## 升级到新版本 Firefox 怎么维护

`tools\fetch_menu_ids.ps1` 一次性扫多个版本的菜单 id。它走 hg 源码，单版本只有几十 KB，不用去下
92 MB 的 linux tar.xz（Mozilla 从 160 左右开始已经不再提供 Windows 的 zip 包）：

```
pwsh -File tools\fetch_menu_ids.ps1 -Versions 161.0.1,162.0
```

脚本按 hg tag 取 `browser.xhtml`，递归展开 `#include`，并按 Windows 构建求值
`#ifdef`（不做这一步 macOS 分支的重复项会混进来），最后输出
`corpus\<版本>\menu_ids.tsv` 和跨版本矩阵 `corpus\matrix.tsv`。`corpus/` 已加进 `.gitignore`，
随时可以重跑。

拿到差异之后：

1. 对照 `src/data.rs` 里的 `ITEMS` 补新 id、删失效 id。
   `id` 是 CSS 选择器，必须和标记里完全一致（注意大小写和下划线，例如
   `context_HidePictureInPictureToggle`）。
2. 把验证过的版本加进 `src/main.rs` 的 `VALIDATED_VERSIONS`，界面就不再对该版本告警。
3. `cargo build --release` 重新打包。旧的 settings.json 里多余 id 不会报错，
   生成 CSS 时会归到“其他”分组。

## 版本状态胶囊

顶部「目标配置」右边的胶囊表示内置菜单数据是否覆盖当前 Firefox：

| 状态 | 含义 |
|---|---|
| 绿点 `162.0 · 已适配` | 版本在 `VALIDATED_VERSIONS` 里，菜单结构与数据逐项一致 |
| 琥珀 `162.0 · 未验证` | 没比对过；点击展开说明，可选「忽略此版本」，记进 settings.json |
| 灰点 `未检测到版本` | 配置目录里没有 compatibility.ini |

切换配置目录或点「重新检测」会清除忽略状态。

## 目录

```
Cargo.toml
src/main.rs      # 界面、配置目录检测、CSS 生成与写入
src/data.rs      # 菜单数据（顺序 = 真实菜单顺序，含场景与出现条件）
README.md
```

## 构建

需要 Rust（stable，MSVC 工具链）：

```bash
cargo build --release
```

### 调试启动（Windows）

双击或命令行运行 `debug_run.bat`：

| 命令 | 作用 |
| --- | --- |
| `debug_run.bat` | debug 编译后启动，控制台不关，panic 与 `eprintln` 都能看到 |
| `debug_run.bat --selftest` | 编译并跑自检 |
| `debug_run.bat --dump` | 输出 场景/id/文案 对照表 |
| `debug_run.bat --run-only` | 不编译，直接跑已有的 debug 产物（改完代码复用上一次构建时用） |
| `debug_run.bat --run-only --theme paper` | `--run-only` 之后的参数原样传给程序 |

debug 版保留控制台（release 版是 `windows_subsystem = "windows"`，不弹黑框），
所以运行时出错、panic 堆栈会直接打印在这个窗口里；脚本最后会显示退出码并 `pause`，
窗口不会一闪而过。`RUST_BACKTRACE=1` 已在脚本里设好。

产物：`target\release\firefox-context-menu-editor.exe`。

字体栈参照 [uulan](https://github.com/jizizr/uulan)：拉丁字母和数字用系统 UI 字体
（Windows 的 Segoe UI / macOS 的 SF / Linux 的 DejaVu），汉字接 Microsoft YaHei UI
（`msyh.ttc` 里的那个 face）。之前优先用等线 `Deng.ttf`，笔画偏细偏方，中文观感差一档，
所以现在雅黑排第一，等线/黑体/宋体依次兜底；macOS 用 PingFang，Linux 用 NotoSansCJK / wqy。
正文基准 14px，小字 12px，等宽 12.5px。

## 用 GitHub Actions 自动编译 + 自动发 Release

工作流文件：`.github/workflows/release.yml`。

触发方式：

| 动作 | 结果 |
| --- | --- |
| 推 `v*` 标签（如 `v1.0.1`） | 三平台编译 → 自动创建 GitHub Release，挂上全部产物 |
| 手动 Run workflow | 只编译，产物留在 Actions 的 artifact 里，不发 Release |

第一次用：

```bash
git init
git add -A
git commit -m "firefox context menu editor"
git branch -M main
git remote add origin git@github.com:<你的账号>/firefox-context-menu-editor.git
git push -u origin main
```

发版：

```bash
git tag v1.0.1
git push origin v1.0.1
```

编译矩阵：

| Runner | target | 产物 |
| --- | --- | --- |
| windows-latest | `x86_64-pc-windows-msvc` | `FirefoxContextMenuEditor-<ver>-windows-x64.exe` |
| macos-latest | `aarch64-apple-darwin` + `x86_64-apple-darwin` | `...-macos-arm64.tar.gz`、`...-macos-x64.tar.gz` |
| ubuntu-22.04 | `x86_64-unknown-linux-gnu` | `...-linux-x64.tar.gz` |

几个实现细节：

- Linux 那台要先装 `libxkbcommon`、`libwayland`、`libgl1-mesa` 等系统库，
  所以 `Cargo.toml` 里给 eframe 开了 `x11` + `wayland` feature（这两个 feature
  在 Windows/macOS 上不影响构建）。
- CI 里会 `rm .cargo/config.toml`，因为那份配置是给国内网络换的 rsproxy 镜像，
  在 GitHub 机器上直接用官方 crates.io 更快更稳；本地开发不受影响。
- 每个平台编译完都会跑一次 `--selftest`（校验 CSS 生成与条目数），挂了就不发版。
- 发布用 `softprops/action-gh-release`，`permissions: contents: write` 已经写好，
  不需要额外配 token。tag 里带 `-`（如 `v1.1.0-beta.1`）会自动标成 pre-release。
- macOS 产物没有签名，用户第一次打开要右键 → 打开，或
  `xattr -dr com.apple.quarantine <解压目录>`。


## 注意

- 只加 `display: none !important`，不改菜单逻辑，快捷键与功能不受影响。
- 成对出现的项（播放/暂停、静音/恢复声音、隐藏/显示控制界面）要一起取消勾选，
  否则另一个会在对应状态下照常出现。
- 隐藏某项后，它前后的分隔线可能变成连着两条，记得把对应 `context-sep-*` 也取消勾选。
- 扩展加到菜单里的项（如 Tampermonkey、屏蔽元素）不在本工具范围内，它们由扩展自己管理。
