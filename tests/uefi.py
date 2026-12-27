"""Cold boot the dedicated offline EFI64 VM. Restore its disconnected UART."""
from pathlib import Path
import hashlib
import os
import subprocess
import time
import uuid

root = Path(__file__).resolve().parents[1]
exe = Path(os.environ["ProgramFiles"]) / "Oracle/VirtualBox/VBoxManage.exe"
image = root / "target/aether/aether-uefi.img"
name = "Aether UEFI - " + hashlib.sha256(image.read_bytes()).hexdigest()[:10].upper()
out = root/"target/uefi"
out.mkdir(parents=True, exist_ok=True)
log = out/(uuid.uuid4().hex+".log")


def manage(*args):
    return subprocess.run([exe, *args], check=True, capture_output=True,
                          timeout=100, text=True).stdout


subprocess.run(["powershell.exe", "-NoProfile", "-File", root/"scripts/virtualbox.ps1",
                "-PrepareOnly", "-Uefi"], check=True, timeout=90,
               env={k:v for k,v in os.environ.items() if k.upper()!='PSMODULEPATH'})
vm = str(uuid.UUID((root/"virtual-machines"/name/"machine.id").read_text().strip()))
info = manage("showvminfo",vm,"--machinereadable").splitlines()
if 'VMState="poweroff"' not in info or 'firmware="EFI64"' not in info:
    raise RuntimeError("Expected a powered-off EFI64 test machine")
started = False
try:
    manage("modifyvm",vm,"--uartmode1","file",log)
    manage("startvm",vm,"--type","headless")
    started=True
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        data=log.read_bytes() if log.exists() else b""
        if b"AETHER_READY" in data or b"AETHER_FAIL" in data:
            break
        time.sleep(.2)
    print(data[-450:],flush=True)
    manage("controlvm",vm,"screenshotpng",out/"desktop.png")
    if any(token not in data for token in [b"BOOT_ENTRY",b"FRAMEBUFFER_OK 1280x800",b"M4_OK",b"NOTES_OK ram",b"AETHER_READY"]):
        raise RuntimeError("UEFI did not reach desktop")
    manage("controlvm",vm,"keyboardputscancode","38","2e","ae","b8")
    time.sleep(1)
    manage("controlvm",vm,"screenshotpng",out/"calculator.png")
    # Ignore the clock and panel. Check a grid across the desktop interior.
    subprocess.run(["powershell.exe", "-NoProfile", "-Command", """
        $ErrorActionPreference='Stop'
        Add-Type -AssemblyName System.Drawing
        $a=[Drawing.Bitmap]::FromFile("$pwd/desktop.png")
        $b=[Drawing.Bitmap]::FromFile("$pwd/calculator.png")
        try {
            $changed=0
            for ($y=80;$y -lt 720;$y+=12) {
                for ($x=120;$x -lt 1160;$x+=12) {
                    if ($a.GetPixel($x,$y).ToArgb() -ne $b.GetPixel($x,$y).ToArgb()) { $changed++ }
                }
            }
            if ($changed -lt 100) {throw 'No window appeared'}
        } finally { $a.Dispose(); $b.Dispose() }
    """], cwd=out, check=True, timeout=20,
                   env={k:v for k,v in os.environ.items() if k.upper()!='PSMODULEPATH'})
    print("PASS EFI64 cold boot")
finally:
    if started and 'VMState="running"' in manage("showvminfo",vm,"--machinereadable"):
        manage("controlvm",vm,"poweroff")
    manage("modifyvm",vm,"--uartmode1","disconnected")
