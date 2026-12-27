@echo off
setlocal
cd /d "%~dp0" || exit /b 1
echo Gxsink native TCP lab - VirtualBox and Python 3.11 or later required.
echo This starts two disposable guests on a private switch. No internet or personal disks.
echo Press Ctrl+L, type lab and press Enter. Use Right Ctrl to release the mouse.
echo Keep this launcher open. Power off the desktop when finished.
if not exist "target\native-reader\client\target\aether\aether.img" goto build
if not exist "target\native-reader\server\target\aether\aether.img" goto build
python -I -B -S tests\virtualbox_network.py --reader --show
if errorlevel 1 pause
exit /b
:build
powershell.exe -NoProfile -File "%~dp0tests\native-reader.ps1" -Show
if errorlevel 1 pause
