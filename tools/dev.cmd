@echo off
rem Double-clickable wrapper for dev.ps1. All arguments are forwarded as-is.
rem Prefers PowerShell 7 (pwsh); falls back to Windows PowerShell 5.1 so the
rem launcher still works on a machine without pwsh installed.

setlocal
set "SELF=%~dp0"

where pwsh >nul 2>nul
if %errorlevel%==0 (
    pwsh -NoProfile -File "%SELF%dev.ps1" %*
) else (
    powershell -NoProfile -ExecutionPolicy Bypass -File "%SELF%dev.ps1" %*
)

rem Keep the console open on failure so a double-click run can be diagnosed.
if %errorlevel% neq 0 pause
