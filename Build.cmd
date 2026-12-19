@echo off
setlocal
cd /d "%~dp0"
powershell.exe -NoProfile -File "%~dp0tools\Build.ps1" -Launch
if errorlevel 1 (
 echo See README.md for prerequisites and troubleshooting.
 pause
 exit /b 1
)
