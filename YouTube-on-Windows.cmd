@echo off
setlocal
set "edge=%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe"
if not exist "%edge%" set "edge=%ProgramFiles%\Microsoft\Edge\Application\msedge.exe"
if not exist "%edge%" (
  echo Edge is unavailable. Open https://www.youtube.com in a Windows browser.
  pause
  exit /b 1
)
echo Opening YouTube in Microsoft Edge InPrivate on Windows, outside Aether.
start "" "%edge%" --inprivate --new-window "https://www.youtube.com/"
