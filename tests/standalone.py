"""Boot the actual portable internet disk without a NIC, launcher or secondary disk."""
import argparse
import hashlib
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time
from zlib import crc32

parser = argparse.ArgumentParser()
parser.add_argument("--wall-clock", action="store_true",
                    help="Include host scheduling and cold CPU translation time in guest timer budgets")
parser.add_argument("--portable", action="store_true",
                    help="Test the actual boot.vdi in the latest local portable export")
options = parser.parse_args()
timing = [] if options.wall_clock else ["-icount", "shift=2,align=off,sleep=off"]

root = Path(__file__).resolve().parents[1]
base = root / "target/internet/target"
qemu = root / ".tools/qemu"
disk = Path(subprocess.check_output(
    [sys.executable, "-I", "-B", "-S", root / "tests/virtual_ssd.py"],
    text=True, cwd=root).strip()).resolve()
if disk.parent != base.resolve() or not disk.name.startswith("ssd-"):
    raise ValueError("unexpected disk")
work = Path(tempfile.mkdtemp(prefix="standalone-", dir=base))
print(work, flush=True)
kernel = (base / "x86_64-unknown-none/release/kernel").read_bytes()
image = disk.read_bytes()
digest = hashlib.sha256(image).digest()
loader = runpy.run_path(str(root / "tests/uefi_image.py"))["check"](image, kernel, ssd=True)
fmt = "raw"
if options.portable:
    original_disk = disk
    from zipfile import ZipFile
    archive = Path((root / "target/portable.log").read_text().splitlines()[-1]).resolve()
    if not archive.is_relative_to((root / "target").resolve()) or archive.name != "Aether-Native-VM.zip":
        raise ValueError("unexpected export")
    runpy.run_path(str(root / "tests/portable_privacy.py"))["verify"](archive)
    with ZipFile(archive) as z:
        if z.getinfo("boot.vdi").file_size > 80 * 1024 * 1024:
            raise ValueError("VDI too large")
        disk = work / "boot.vdi"
        disk.write_bytes(z.read("boot.vdi"))
    subprocess.run([qemu / "qemu-img.exe", "compare", "-f", "vdi", "-F", "raw",
                    disk, original_disk], check=True)
    fmt = "vdi"
before = hashlib.sha256(disk.read_bytes()).digest()
firmware = (qemu / "share/edk2-x86_64-code.fd").read_bytes()
(work / "uefi.fd").write_bytes(firmware.rjust(4*1024*1024, b"\xff"))
for name, devices in [
    ("AHCI", ["-device", "ich9-ahci,id=ssd,addr=0b.0", "-device", "ide-hd,drive=boot,bus=ssd.0"]),
    ("NVME", ["-device", "nvme,drive=boot,serial=AETHERSSD,addr=0b.0"]),
]:
    log = work / (name + ".log")
    cmd = [qemu / "qemu-system-x86_64.exe", "-machine", "pc,accel=tcg", "-cpu", "max",
           *timing,
           "-m", "4096", "-smp", "1", "-display", "none", "-vga", "none",
           "-device", "VGA,vgamem_mb=4,xres=1280,yres=800", "-nic", "none",
           "-monitor", "none", "-no-reboot", "-serial", "file:"+log.name,
           "-bios", "uefi.fd", "-drive", f"file={disk},if=none,id=boot,format={fmt},snapshot=on",
           *devices]
    with subprocess.Popen(cmd, cwd=work, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL) as proc:
        try:
            deadline = time.monotonic() + 160
            while time.monotonic() < deadline and proc.poll() is None:
                data = log.read_bytes() if log.exists() else b""
                if any(t in data for t in [b"AETHER_FAIL", b"AETHER_READY", b"No bootable option"]):
                    break
                time.sleep(.2)
        finally:
            if proc.poll() is None:
                proc.terminate()
            proc.wait(timeout=10)
    data = log.read_bytes() if log.exists() else b""
    expected = ["STORAGE_READ_OK "+name, "STORAGE_SLOT 11", "GPT_MIRRORS_OK", "NET_OFFLINE",
                "DOM_TEXT_OK", "JS_ISOLATION_OK", "DESKTOP_OK", "AETHER_READY",
                f"FAT_EFI_OK {len(loader)} {crc32(loader):08x}",
                f"FAT_KERNEL_OK {len(kernel)} {crc32(kernel):08x}"]
    if b"FAIL" in data or any(token.encode() not in data.splitlines() for token in expected):
        raise RuntimeError((name, data[-650:]))
    if hashlib.sha256(disk.read_bytes()).digest() != before:
        raise RuntimeError("boot image modified")
    print("PASS", name, fmt, "portable image without NIC", digest.hex(), flush=True)
