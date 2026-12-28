"""Cold-boot journal tests on disposable files. Never accept a disk argument."""
from pathlib import Path
import runpy
from struct import pack_into, unpack_from
import subprocess
import tempfile
import time
from zlib import crc32

root = Path(__file__).resolve().parents[1]
base = root / "target/journal/target"
qemu = root / ".tools/qemu"
source = base / "aether/aether-uefi.img"
original = source.read_bytes()
kernel = (base / "x86_64-unknown-none/release/kernel").read_bytes()
runpy.run_path(str(root / "tests/uefi_image.py"))["check"](original, kernel, lab=True)
last, start = 8319, 6144
offset = start * 512
alpha, beta = b"Aether test alpha", b"Aether test beta"


def fixture(bad_type=False):
    raw = bytearray((last + 1) * 512)
    raw[:4130 * 512] = original[:4130 * 512]
    pack_into("<I", raw, 458, last)
    entries = raw[1024:34 * 512]
    pack_into("<16s16sQQ", entries, 128, b"AETHER-LAB-TYPE1", b"AETHER-LAB-UUID1", start, 8191)
    if bad_type:
        entries[128] ^= 1
    for current, other, table in [(1, last, 2), (last, 1, last - 32)]:
        h = bytearray(original[512:1024])
        pack_into("<I", h, 16, 0)
        pack_into("<QQQQ", h, 24, current, other, 34, last - 33)
        pack_into("<Q", h, 72, table)
        pack_into("<I", h, 88, crc32(entries))
        pack_into("<I", h, 16, crc32(h[:92]))
        raw[512 * current:512 * (current + 1)] = h
        raw[512 * table:512 * (table + 32)] = entries
    pack_into("<32s32sB", raw, offset, b"AETHER-NOTES-V1", b"AETHER-DISPOSABLE-JOURNAL-V1", 1)
    return raw


def expected_disk(raw, stage):
    expected = raw.copy()
    if stage in (1, 2, 3):
        header, text, version = (18, alpha, 1) if stage == 1 else (1, beta, 2)
        pos = offset + header * 512
        expected[pos + 512:pos + 1024] = text.ljust(512, b"\0")
        if stage != 2:
            pack_into("<8sQII", expected, pos, b"AETHNT1\0", version, len(text), crc32(text))
            pack_into("<I", expected, pos + 24, crc32(expected[pos:pos + 24]))
    return expected


def boot(folder, mode, devices, raw, stage, marker):
    disk = folder / (mode + ".img")
    log = folder / f"{mode}-{stage}.log"
    disk.write_bytes(raw)
    cmd = [qemu / "qemu-system-x86_64.exe", "-machine", "pc,accel=tcg", "-cpu", "max",
           "-m", "4096", "-smp", "1", "-display", "none", "-vga", "none", "-device",
           "VGA,vgamem_mb=4,xres=1280,yres=800", "-nic", "none", "-monitor", "none",
           "-no-reboot", "-serial", "file:" + log.name, "-drive", "if=pflash,format=raw,unit=0,readonly=on,file=uefi.fd",
           "-drive", "if=pflash,format=raw,unit=1,file=vars.fd", "-drive",
           "file=" + disk.name + ",if=none,id=test,format=raw,cache=writeback", *devices]
    with subprocess.Popen(cmd, cwd=folder, stdin=subprocess.DEVNULL) as proc:
        try:
            deadline = time.monotonic() + 100
            while time.monotonic() < deadline and proc.poll() is None:
                data = log.read_bytes() if log.exists() else b""
                if any(m in data for m in (b"JOURNAL_CUT_READY", b"AETHER_FAIL", b"AETHER_READY")):
                    break
                time.sleep(.1)
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=10)
    events = log.read_bytes()
    if marker not in events or (stage > 0 and b"AETHER_FAIL" in events):
        raise RuntimeError((mode, stage, events[-450:]))
    if stage > 0 and stage != 2 and b"AETHER_READY" not in events:
        raise RuntimeError("did not reach desktop")
    if stage == 2 and b"JOURNAL_OK" in events:
        raise RuntimeError("cut was too late")
    after = disk.read_bytes()
    if after != expected_disk(raw, stage) or source.read_bytes() != original:
        raise RuntimeError(("unexpected disk contents", mode, stage))
    print("PASS", mode, stage, marker.decode(), flush=True)
    return bytearray(after)


folder = Path(tempfile.mkdtemp(dir=base))
print(folder, flush=True)
firmware = (qemu / "share/edk2-x86_64-code.fd").read_bytes()
# The Windows distribution omits edk2-i386-vars.fd. Supply a blank 528 KiB
# OVMF flash volume so the firmware never uses an NvVars file on the ESP.
if len(firmware) != 0x37C000:
    raise ValueError("expected 4 MiB OVMF layout")
nv = bytearray(b"\xff" * 0x84000)
pack_into("<16x16sQ4sIHH3xBIIII", nv, 0, bytes.fromhex("8d2bf1ff96768b4ca9852747075b4f50"),
          len(nv), b"_FVH", 0x4feff, 72, 0, 2, len(nv) // 4096, 4096, 0, 0)
pack_into("<H", nv, 50, -sum(unpack_from("<36H", nv)) & 0xffff)
pack_into("<16sIBB6x", nv, 72, bytes.fromhex("782cf3aa7b949a43a1802e144ec37792"),
          0x40000 - 72, 0x5a, 0xfe)
(folder / "uefi.fd").write_bytes(firmware)
(folder / "vars.fd").write_bytes(nv)
for mode, devices in [
    ("AHCI", ["-device", "ich9-ahci,id=ssd,addr=05.0", "-device", "ide-hd,drive=test,bus=ssd.0"]),
    ("NVME", ["-device", "nvme,drive=test,serial=AETHERLAB,addr=05.0"]),
]:
    raw = fixture()
    for stage in range(1, 6):
        raw[offset + 64] = stage
        if stage == 5:
            raw[offset + 1024] ^= 1  # Corrupt beta. Recover alpha from its other slot.
        marker = b"JOURNAL_CUT_READY" if stage == 2 else f"JOURNAL_OK {stage}".encode()
        raw = boot(folder, mode, devices, raw, stage, marker)
    bad = fixture()
    bad[offset + 32] ^= 1
    boot(folder, mode, devices, bad, 0, b"AETHER_FAIL journal marker")
    boot(folder, mode, devices, fixture(True), -1, b"AETHER_FAIL EFI partition")
