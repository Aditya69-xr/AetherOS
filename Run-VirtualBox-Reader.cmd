@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "resolver=cloudflare"
if /i "%~1"=="google" set "resolver=google"
echo Gxsink text Reader uses a separate 4 GiB VirtualBox VM and Windows HTTPS helper.
echo Sites can see the host IP. Keep this window open. Power off instead of saving state.
python -I -S -B reader\virtualbox.py %resolver%
if errorlevel 1 pause
