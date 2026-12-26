@echo off
setlocal
cd /d "%~dp0" || exit /b 1
echo Aether Workspace is offline. Files are stored unencrypted in a separate VirtualBox disk.
powershell.exe -NoProfile -File "%~dp0scripts\virtualbox.ps1" -Workspace
if errorlevel 1 pause
