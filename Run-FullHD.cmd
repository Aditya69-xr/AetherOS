@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not exist "target\release\xtask.exe" goto setup
if exist "target\aether\aether.img" goto launch
:setup
powershell.exe -NoProfile -File "%~dp0setup.ps1" -Headless
if errorlevel 1 goto failed
:launch
powershell.exe -NoProfile -File "%~dp0dev.ps1" private -Display 1080 -Ram 4096
if not errorlevel 1 exit /b 0
:failed
pause
exit /b 1
