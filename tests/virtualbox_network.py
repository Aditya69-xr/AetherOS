"""Disposable Aether guests on a fresh VirtualBox internal switch."""
from pathlib import Path
import os
import runpy
import sys
import subprocess
import time
import uuid
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]
reader = "--reader" in sys.argv
show = reader and "--show" in sys.argv
lab = root / ("target/native-reader" if reader else "target/pcnet-lab")
switch = "aether-" + uuid.uuid4().hex
folder = lab / switch
exe = Path(os.environ["ProgramFiles"]) / "Oracle/VirtualBox/VBoxManage.exe"


def manage(*args):
    result = subprocess.run([exe, *args], capture_output=True, timeout=90, text=True)
    if result.returncode:
        raise RuntimeError(result.stderr)
    return result.stdout


def create(role, mac, ram, ids):
    name = switch + "-" + role
    manage("createvm", "--name", name, "--basefolder", folder, "--ostype", "Other_64", "--register")
    config = folder / name / (name + ".vbox")
    vm = str(uuid.UUID(ET.parse(config).find("{*}Machine").get("uuid")))
    ids.append(vm)
    disk = config.parent / "boot.vdi"
    image = (lab / role if reader else lab) / "target/aether/aether.img"
    raw = folder / (role+".raw")
    with raw.open("xb") as output:
        if not 512 <= image.stat().st_size <= 16*1024*1024:
            raise ValueError("invalid guest image size")
        output.write(image.read_bytes())
        output.truncate(16*1024*1024)
    manage("convertfromraw", raw, disk, "--format", "VDI")
    raw.unlink()
    manage("modifyvm", vm, "--memory", str(ram), "--cpus", "1", "--ioapic", "on",
           "--graphicscontroller", "vboxvga", "--vram", "32", "--boot1", "disk",
           "--boot2", "none", "--boot3", "none", "--boot4", "none",
           "--nic1", "intnet", "--intnet1", switch, "--nic-type1", "Am79C973",
           "--mac-address1", mac, "--nic-trace1", "on", "--nic-trace-file1", folder / (role+".pcap"),
           "--audio-enabled", "off", "--clipboard-mode", "disabled", "--drag-and-drop", "disabled",
           "--vrde", "off", "--uart1", "0x3f8", "4", "--uartmode1", "file", folder / (role+".log"))
    manage("storagectl", vm, "--name", "IDE", "--add", "ide", "--controller", "PIIX4")
    manage("storageattach", vm, "--storagectl", "IDE", "--port", "0", "--device", "0",
           "--type", "hdd", "--medium", disk)
    if reader and role == "client":
        manage("setextradata",vm,"CustomVideoMode1","1280x720x32")
    if show and role == "server":
        manage("modifyvm",vm,"--cpu-execution-cap","20")
    info = manage("showvminfo", vm, "--machinereadable").splitlines()
    required = ['nic1="intnet"', f'intnet1="{switch}"', *[f'nic{i}="none"' for i in range(2,9)]]
    if not all(item in info for item in required):
        raise RuntimeError("unexpected network settings")
    return vm


def wait(role, marker, count=1):
    path = folder / (role + ".log")
    deadline = time.monotonic()+35
    while time.monotonic() < deadline:
        lines = path.read_bytes().splitlines() if path.exists() else []
        if lines.count(marker) >= count:
            print(role, lines, flush=True)
            return
        if any(line.startswith(b"AETHER_FAIL") for line in lines):
            break
        if role=="server" and lines and lines[-1] not in (b"BOOT", b"READY") and path.read_bytes().endswith(b"\n"):
            break
        time.sleep(.1)
    raise RuntimeError((role, marker, lines))


def run():
    folder.mkdir(parents=True)
    print(folder, flush=True)
    ids = []
    try:
        server = create("server", "52550A000202", 256, ids)
        client = create("client", "525400123456", 4096, ids)
        manage("startvm", server, "--type", "headless")
        wait("server", b"READY")
        manage("startvm", client, "--type", "gui" if show else "headless")
        if reader:
            wait("client", b"AETHER_READY")
            if show:
                print("Ctrl+L, type lab and press Enter. Power off to exit.", flush=True)
                while 'VMState="running"' in manage("showvminfo", client, "--machinereadable"):
                    time.sleep(2)
                return
            def control(*args):
                manage("controlvm", client, *args)
                time.sleep(.45)
            for address in ("example.com", "lab"):
                control("keyboardputscancode", "1d","26","a6","9d")
                control("keyboardputstring",address)
                assert b"SERVED" not in (folder/"server.log").read_bytes()
                control("keyboardputscancode", "1c","9c")
                if address != "lab":
                    control("screenshotpng", folder/"blocked.png")
                    assert b"LAB_FINISHED" not in (folder/"client.log").read_bytes()
            wait("client",b"LAB_FINISHED")
            time.sleep(.6)
            control("screenshotpng",folder/"page.png")
            control("keyboardputscancode","1d","26","a6","9d")
            control("keyboardputstring","lab")
            assert (folder/"server.log").read_bytes().count(b"SERVED")==1
            control("keyboardputscancode","1c","9c")
            wait("client",b"LAB_FINISHED",2)
            wait("server",b"SERVED",2)
        else:
            wait("client", b"TCP_OK")
        wait("server", b"SERVED")
    finally:
        errors = []
        for vm in reversed(ids):
            try:
                info = manage("showvminfo", vm, "--machinereadable")
                if 'VMState="running"' in info:
                    manage("controlvm", vm, "poweroff")
                manage("unregistervm", vm, "--delete")
            except Exception as exc:
                errors.append(exc)
        if errors:
            raise ExceptionGroup("disposable VM cleanup", errors)



if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    run()
    if not show:
        runpy.run_path(str(root / 'tests/pcnet_capture.py'))['check'](folder, reader)
