"""Read-only structural checks for the 2 and 4 MiB Aether EFI partition."""
from pathlib import Path
from struct import unpack_from
from zlib import crc32

ROOT = Path(__file__).resolve().parents[1] / "target/internet/target"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def check(raw, kernel, ssd=False, lab=False):
    require(not (ssd and lab),"conflicting layouts")
    sectors, table=(4096,6) if lab else (8192,12)
    if ssd:
        require(len(raw) in (64*1024**2, 96*1024**2), "unexpected SATA fixture")
    last, esp = (len(raw)//512-1, 2048) if ssd else (sectors+127, 34)
    require(len(raw) == (last+1) * 512, "unexpected image size")
    require(raw[510:512] == b"\x55\xaa" and raw[446] == 0 and raw[450] == 0xee and not any(raw[462:510])
            and unpack_from("<II", raw, 454) == (1, last), "protective MBR")

    def gpt(current, backup, start):
        header = bytearray(raw[current*512:current*512+92])
        require(unpack_from("<8sII", header) == (b"EFI PART", 65536, 92), "GPT format")
        require(not any(header[20:24]) and any(header[56:72])
                and not any(raw[current*512+92:(current+1)*512]), "GPT reserved fields")
        checksum = unpack_from("<I", header, 16)[0]
        header[16:20] = bytes(4)
        require(crc32(header) == checksum, "GPT header CRC")
        require(unpack_from("<QQQQ", header, 24) == (current, backup, 34, last-33)
                and unpack_from("<QII", header, 72) == (start, 128, 128), "GPT layout")
        entries = raw[start*512:(start+32)*512]
        require(crc32(entries) == unpack_from("<I", header, 88)[0], "GPT entries CRC")
        return header[56:72], entries

    primary = gpt(1, last, 2)
    require(primary == gpt(last, 1, last-32), "GPT mirrors")
    entries = primary[1]
    require(entries[:16] == bytes.fromhex("28732ac11ff8d211ba4b00a0c93ec93b")
            and not any(entries[48:56]) and any(entries[16:32]) and entries[16:32] != primary[0]
            and unpack_from("<QQ", entries, 32) == (esp, esp+sectors-1)
            and not any(entries[128:]), "EFI partition")
    # A fresh distribution has no data outside the ESP and GPT. Compare
    # in chunks so the virtual SSD does not need a second full copy.
    for lo, hi in ((34, esp), (esp + sectors, last - 32)):
        for i in range(lo, hi, 2048):
            count = min(2048, hi - i) * 512
            require(raw[i*512:i*512+count] == bytes(count), "data outside boot volume")
    fs = raw[esp*512:(esp+sectors)*512]
    require(fs[510:512] == b"\x55\xaa" and
            unpack_from("<HBHBHHBH", fs, 11) == (512, 2, 1, 2, 512, sectors, 248, table), "FAT12 layout")
    require(unpack_from("<I",fs,28)[0] == (esp if ssd else 0), "FAT offset")
    root_start=1+2*table
    data_start=root_start+32
    fat=fs[512:(1+table)*512]
    require(fat == fs[(1+table)*512:root_start*512], "FAT mirrors")
    root = fs[root_start*512:data_start*512]
    seen = set()

    def read(directory, name, folder=False):
        matches = []
        for i in range(0, len(directory), 32):
            row = directory[i:i+32]
            if not row[0]:
                break
            if row[:11] == name:
                matches.append(row)
        require(len(matches) == 1, "missing or duplicate boot entry")
        row = matches[0]
        require(row[11] == (16 if folder else 0), "directory attribute")
        cluster, length = unpack_from("<HI", row, 26)
        data = bytearray()
        while cluster < 0xff8:
            pos = data_start*512 + (cluster-2)*1024
            require(2 <= cluster and pos+1024 <= len(fs) and cluster not in seen,
                    "invalid, shared or cyclic FAT chain")
            seen.add(cluster)
            data.extend(fs[pos:pos+1024])
            pair = unpack_from("<H", fat, cluster*3//2)[0]
            cluster = (pair >> (4 if cluster % 2 else 0)) & 4095
        require((folder and length == 0 and data) or
                (not folder and len(data)-1024 < length <= len(data) and length), "file size")
        if not folder:
            require(not any(data[length:]), "data after file")
        return data if folder else data[:length]

    # Match the pinned bootloader configuration byte for byte, including
    # both logging switches. Duplicate keys and appended data must fail.
    config = read(root, b"BOOT~1  JSO")
    require(config == b'''{
  "frame_buffer": {
    "minimum_framebuffer_height": 768,
    "minimum_framebuffer_width": 1024
  },
  "log_level": "Trace",
  "frame_buffer_logging": false,
  "serial_logging": false,
  "_test_sentinel": 0
}''', "unexpected boot settings")
    efi = read(root, b"EFI        ", True)
    boot = read(efi, b"BOOT       ", True)
    app = read(boot, b"BOOTX64 EFI")
    require(len(app) >= 64 and app[:2] == b"MZ", "EFI loader")
    pe = unpack_from("<I", app, 60)[0]
    require(app[pe:pe+6] == b"PE\0\0d\x86" and app[pe+92:pe+94] == b"\x0a\0",
            "x64 EFI application")
    require(read(root, b"KERNEL~1   ") == kernel, "kernel differs from build")
    # Only the generated directory records are expected. In particular
    # reject deleted entries and a firmware-created NvVars file.
    for directory, count in ((root, 7), (efi, 6), (boot, 6)):
        require(all(directory[i*32] not in (0, 229) for i in range(count))
                and not any(directory[count*32:]), "unexpected directory contents")
    for pos in range(data_start*512, len(fs), 1024):
        cluster = 2 + (pos - data_start*512)//1024
        if cluster not in seen:
            require(not any(fs[pos:pos+1024]), "data in unused FAT space")
    return bytes(app)


if __name__ == "__main__":
    import sys
    if sys.argv[1:2]==["--guest-files"]:
        kernel=Path(sys.argv[3]).read_bytes()
        app=check(Path(sys.argv[2]).read_bytes(),kernel,ssd=True)
        print(f"FAT_EFI_OK {len(app)} {crc32(app):08x}")
        print(f"FAT_KERNEL_OK {len(kernel)} {crc32(kernel):08x}")
        sys.exit(0)
    disk = bytearray((ROOT/"aether/aether-uefi.img").read_bytes())
    expected = (ROOT/"x86_64-unknown-none/release/kernel").read_bytes()
    check(disk, expected)
    for offset in (446, 462, 509, 604, -1, 34*512+28, 510, 528, 1024, -512, -1024, 34*512+11, 35*512, disk.index(b"BOOTX64 EFI"),
                   disk.index(expected)+64, disk.index(b'"serial_logging"')+18,
                   disk.index(b'"_test_sentinel"')+64, disk.index(b"KERNEL~1   ")+64,
                   (34+8192)*512-1, (34+8192)*512):
        disk[offset] ^= 1
        try:
            check(disk, expected)
        except ValueError:
            pass
        else:
            raise RuntimeError(f"accepted mutation at {offset}")
        finally:
            disk[offset] ^= 1
    print("PASS GPT mirrors, FAT12 chains, x64 EFI loader, exact kernel, empty gaps, boot settings and 20 corruption cases")
