@echo off
setlocal
cd /d "%~dp0"
if not exist "target\release\xtask.exe" goto setup
if not exist "target\aether\aether.img" goto setup
powershell.exe -NoProfile -File "%~dp0dev.ps1" launch
if errorlevel 1 (
  pause
  exit /b 1
)
exit /b 0
:setup
call "%~dp0Build-Aether.cmd"
