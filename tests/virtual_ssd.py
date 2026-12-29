"""Construct a disposable, aligned 64 or 96 MiB SATA test disk in target only."""
from pathlib import Path
from struct import pack_into
from zlib import crc32
import runpy
import tempfile
import argparse

validator = runpy.run_path(str(Path(__file__).with_name("uefi_image.py")))
root, check = validator["ROOT"], validator["check"]
image = (root/"aether/aether-uefi.img").read_bytes()
kernel = (root/"x86_64-unknown-none/release/kernel").read_bytes()
check(image, kernel)
parser = argparse.ArgumentParser()
parser.add_argument("--mib", type=int, choices=(64, 96), default=64)
disk = bytearray(parser.parse_args().mib * 1024 * 1024)
last = len(disk)//512 - 1
disk[:512] = image[:512]
pack_into("<I", disk, 458, last)
esp = 2048
disk[esp*512:(esp+8192)*512] = image[34*512:8226*512]
pack_into("<I", disk, esp*512+28, esp)
entries = bytearray(image[1024:34*512])
pack_into("<QQ", entries, 32, esp, esp+8191)
for sector, mirror, start in [(1, last, 2), (last, 1, last-32)]:
    header = bytearray(image[512:1024])
    pack_into("<I", header, 16, 0)
    pack_into("<QQQQ", header, 24, sector, mirror, 34, last-33)
    pack_into("<Q", header, 72, start)
    pack_into("<I", header, 88, crc32(entries))
    pack_into("<I", header, 16, crc32(header[:92]))
    disk[sector*512:(sector+1)*512] = header
    disk[start*512:(start+32)*512] = entries
check(disk, kernel, ssd=True)
for pos in [458, 528, 1056, -512, -1024, esp*512+510, 34*512, (esp+8192)*512]:
    disk[pos] ^= 1
    try:
        check(disk, kernel, ssd=True)
    except ValueError:
        pass
    else:
        raise RuntimeError("accepted damaged SATA image")
    finally:
        disk[pos] ^= 1
with tempfile.NamedTemporaryFile(dir=root, prefix="ssd-", suffix=".img", delete=False) as f:
    f.write(disk)
    print(f.name)
