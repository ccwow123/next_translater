@echo off
rem Double-clickable wrapper for build.ps1. All arguments are forwarded as-is.
rem Requires PowerShell 7 (pwsh). Unlike dev.cmd there is intentionally NO
rem PowerShell 5.1 fallback - build.ps1 itself refuses to run under PS5.

setlocal
set "SELF=%~dp0"

where pwsh >nul 2>nul
if %errorlevel%==0 (
    pwsh -NoProfile -ExecutionPolicy Bypass -File "%SELF%build.ps1" %*
) else (
    rem NOTE: within an if-block, never put parens in echo text. A stray
    rem closing paren ends the block early and cmd fails with a parse error.
    echo [build] ERROR: PowerShell 7 pwsh not found on PATH.
    echo Install it with: winget install Microsoft.PowerShell
    pause
    exit /b 1
)

rem Keep the console open on failure so a double-click run can be diagnosed.
if %errorlevel% neq 0 pause
