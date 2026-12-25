@echo off
setlocal
cd /d "%~dp0"
set "IDE=D:\Antigravity IDE\bin\antigravity-ide.cmd"
if not exist "%IDE%" set "IDE=antigravity-ide.cmd"
call "%IDE%" chat --new-window --mode agent --add-file "%CD%\Aether_Antigravity_v3.md" --add-file "%CD%\README.md" "Work only in the current AetherOS project directory. Read README.md, Aether_Antigravity_v3.md and Aether_Desktop_v3.html. Continue the existing Rust kernel M0 and M1 implementation, do not replace it. Run doctor and check, verify toolchain prerequisites, build and run the QEMU smoke test twice when possible. Record actual results in docs/boot.md. Read HANDOFF.txt. The user authorized the required tool installations. Run setup.ps1 -Headless. Do not alter boot settings or physical disks or publish. Never claim success without fresh guest serial output."
if errorlevel 1 pause

