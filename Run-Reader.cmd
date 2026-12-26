@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not exist "target\aether\aether.img" goto setup
if exist ".tools\qemu\qemu-system-x86_64.exe" goto ready
:setup
(
  powershell.exe -NoProfile -File "%~dp0setup.ps1" -Headless
  if errorlevel 1 goto failed
)
:ready
set "resolver=cloudflare"
if /i "%~1"=="google" set "resolver=google"
echo Gxsink HTTPS text reader - RAM only - encrypted DNS via %resolver%
echo Enter an HTTPS address in Gxsink. Sites can see your IP address.
python -I -B -S reader\launch.py %resolver%
if not errorlevel 1 exit /b 0
:failed
echo Gxsink needs local QEMU, Python 3.14 and the verified certifi bundle. See README.md.
pause
exit /b 1
