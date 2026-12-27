@echo off
setlocal
cd /d "%~dp0" || exit /b 1
powershell.exe -NoProfile -File "%~dp0scripts\virtualbox.ps1" -Uefi
if errorlevel 1 pause
