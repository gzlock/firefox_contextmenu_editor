@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

rem ============================================================
rem  Firefox 右键菜单编辑器 - 调试启动
rem  用法:
rem    debug-run.bat                 编译(debug)并启动，控制台保留
rem    debug-run.bat --selftest      编译并跑自检
rem    debug-run.bat --dump          编译并输出菜单对照表
rem    debug-run.bat --run-only      不编译，直接跑已有的 debug 产物
rem ============================================================

set "CARGO=cargo"
where cargo >nul 2>nul
if errorlevel 1 set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"

if /i "%~1"=="--run-only" goto runonly

if not "%CARGO%"=="cargo" if not exist "%CARGO%" (
    echo [debug] 找不到 cargo，请确认 Rust 已安装。
    pause
    exit /b 1
)

echo [debug] 目录: %CD%
echo [debug] cargo: %CARGO%
echo [debug] 模式: debug 构建 + 运行（关闭窗口前控制台不会消失）
echo.

set RUST_BACKTRACE=1
set CARGO_TERM_COLOR=never

call "%CARGO%" run -- %*
set "CODE=%ERRORLEVEL%"

echo.
echo [debug] 进程退出码 = %CODE%
if not "%CODE%"=="0" echo [debug] 非 0 退出：上面就是错误信息或 panic 位置。
echo.
pause
exit /b %CODE%

:runonly
if not exist "target\debug\firefox-context-menu-editor.exe" (
    echo [debug] 还没有 debug 产物，请先不带 --run-only 跑一次。
    pause
    exit /b 1
)
echo [debug] 直接运行 target\debug\firefox-context-menu-editor.exe
echo.
"target\debug\firefox-context-menu-editor.exe" %2 %3 %4 %5 %6 %7 %8 %9
set "CODE=%ERRORLEVEL%"
echo.
echo [debug] 进程退出码 = %CODE%
echo.
pause
exit /b %CODE%
