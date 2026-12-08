@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

rem ============================================================
rem  Firefox context menu editor - debug launcher
rem  Keep this file ASCII only: non-ASCII bytes inside a .bat can
rem  desync cmd's line parser after chcp switches the code page,
rem  and cmd then executes a fragment of a line (e.g. "_run.bat").
rem
rem    debug_run.bat                 debug build + run
rem    debug_run.bat --selftest      build + selftest
rem    debug_run.bat --dump          build + dump table
rem    debug_run.bat --run-only      run existing debug build
rem ============================================================

set "CARGO=cargo"
where cargo >nul 2>nul
if errorlevel 1 set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"

if not "%CARGO%"=="cargo" if not exist "%CARGO%" goto nocargo
if /i "%~1"=="--run-only" goto runonly

echo [debug] dir    : %CD%
echo [debug] cargo  : %CARGO%
echo [debug] mode   : debug build + run (console stays open)
echo [debug] cmdline: %cmdcmdline%
echo.

set RUST_BACKTRACE=1
set CARGO_TERM_COLOR=never

call "%CARGO%" run -- %*
set "CODE=%ERRORLEVEL%"

echo.
echo [debug] exit code = %CODE%
if not "%CODE%"=="0" echo [debug] non-zero exit, see messages above.
echo.
pause
exit /b %CODE%

:nocargo
echo [debug] cargo not found. Install Rust first.
pause
exit /b 1

:runonly
if not exist "target\debug\firefox-context-menu-editor.exe" goto nobuild
echo [debug] run target\debug\firefox-context-menu-editor.exe
echo.
"target\debug\firefox-context-menu-editor.exe" %2 %3 %4 %5 %6 %7 %8 %9
set "CODE=%ERRORLEVEL%"
echo.
echo [debug] exit code = %CODE%
echo.
pause
exit /b %CODE%

:nobuild
echo [debug] no debug build yet, run without --run-only first.
pause
exit /b 1
