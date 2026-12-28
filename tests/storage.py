"""Cold boot Aether under QEMU with a single emulated AHCI or NVMe drive."""
import hashlib
from pathlib import Path
import subprocess
import tempfile
import time
import sys
import struct
from zlib import crc32
import runpy
audio="--audio" in sys.argv
negative="--bad-mirror" in sys.argv
bad_fat="--bad-fat" in sys.argv
if negative and bad_fat:
    raise ValueError("select a single corruption test")

root=Path(__file__).resolve().parents[1]
qemu=root/".tools/qemu"
base=root/"target/storage/target"
source=base/"aether/aether-uefi.img"
image=source.read_bytes()
kernel=(base/"x86_64-unknown-none/release/kernel").read_bytes()
check=runpy.run_path(str(root/"tests/uefi_image.py"))["check"]
loader=check(image,kernel,lab=True)
firmware=(qemu/"share/edk2-x86_64-code.fd").read_bytes()
folder=Path(tempfile.mkdtemp(dir=base))
print(folder,flush=True)
(folder/"uefi.fd").write_bytes(firmware.rjust(4*1024*1024,b"\xff"))
for mode,devices in [
    ("AHCI",["-device","ich9-ahci,id=ssd,addr=05.0","-device","ide-hd,drive=test,bus=ssd.0"]),
    ("NVME",["-device","nvme,drive=test,serial=AETHERLAB,addr=05.0"]),
]:
    log=folder/(mode+".log")
    disk=folder/(mode+".img")
    payload=bytearray(image)
    if negative:
        # A valid CRC on each header must not hide mismatched disk identities.
        payload[-512+56]^=1
        struct.pack_into("<I",payload,len(payload)-512+16,0)
        struct.pack_into("<I",payload,len(payload)-512+16,crc32(payload[-512:-420]))
    if bad_fat:
        # Change only a high unused entry in the second FAT. The boot files
        # remain readable, so the guest must detect the mismatch independently.
        payload[(34+1+6)*512+3000]^=1
    disk.write_bytes(payload)
    cmd=[qemu/"qemu-system-x86_64.exe","-machine","pc,accel=tcg","-cpu","max","-m","4096","-smp","1",
         "-display","none","-vga","none","-device","VGA,vgamem_mb=4,xres=1280,yres=800","-nic","none","-monitor","none","-no-reboot",
         "-serial","file:"+log.name,"-bios","uefi.fd","-drive","file="+disk.name+",if=none,id=test,format=raw,snapshot=on",*devices]
    wav=folder/(mode+".wav")
    if audio:
        cmd[cmd.index("-monitor")+1]="stdio"
        cmd.extend(["-audiodev","wav,id=sink,out.frequency=48000,out.channels=2,out.format=s16,path="+wav.name,
                    "-device","AC97,addr=06.0,audiodev=sink"])
    with subprocess.Popen(cmd,cwd=folder,stdin=subprocess.PIPE,stdout=subprocess.DEVNULL) as proc:
        try:
            deadline=time.monotonic()+120
            while time.monotonic()<deadline and proc.poll() is None:
                data=log.read_bytes() if log.exists() else b""
                if b"AETHER_READY" in data or b"AETHER_FAIL" in data:
                    break
                time.sleep(.2)
        finally:
            if proc.poll() is None:
                if audio:
                    proc.communicate(b"quit\n",timeout=10)
                else:
                    proc.terminate()
            proc.wait(timeout=10)
    data=log.read_bytes() if log.exists() else b""
    if disk.read_bytes()!=payload or source.read_bytes()!=image:
        raise RuntimeError("disk file changed")
    if negative:
        if b"AETHER_FAIL GPT identity" not in data or b"AETHER_READY" in data:
            raise RuntimeError(("mirror mismatch was not rejected",mode,data[-350:]))
        print("PASS",mode,"rejected inconsistent GPT identity")
        continue
    if bad_fat:
        if b"AETHER_FAIL FAT mirrors" not in data or b"AETHER_READY" in data:
            raise RuntimeError(("FAT mismatch was not rejected",mode,data[-350:]))
        print("PASS",mode,"rejected divergent FAT")
        continue
    loader_marker=f"FAT_EFI_OK {len(loader)} {crc32(loader):08x}".encode()
    if loader_marker not in data:
        raise RuntimeError(("EFI file mismatch",mode,data[-420:]))
    print("PASS",mode,loader_marker.decode())
    marker=f"FAT_KERNEL_OK {len(kernel)} {crc32(kernel):08x}".encode()
    if marker not in data:
        raise RuntimeError(("kernel file mismatch",mode,data[-420:]))
    print("PASS",mode,marker.decode())
    if b"GPT_MIRRORS_OK" not in data or b"AETHER_READY" not in data or b"STORAGE_READ_OK "+mode.encode() not in data:
        raise RuntimeError((mode,data[-420:]))
    if audio:
        if b"AUDIO_DMA_OK" not in data:
            raise RuntimeError("No audio completion")
        # QEMU's Windows WAV sink can leave both RIFF lengths zero on quit.
        # Validate PCM metadata and inspect actual samples independently.
        raw=wav.read_bytes()
        if (raw[:4]!=b"RIFF" or raw[8:16]!=b"WAVEfmt " or raw[36:40]!=b"data"
                or struct.unpack_from("<IHHIIHH",raw,16)!=(16,1,2,48000,192000,4,16)):
            raise RuntimeError("Unexpected PCM format")
        samples=list(struct.iter_unpack("<hh",raw[44:]))
        active=[(l,r) for l,r in samples if abs(l)>100]
        if len(active)!=3072 or any(l*r>=0 or (l>0)!=(i%48<24) for i,(l,r) in enumerate(active)):
            raise RuntimeError(("Stereo DMA mismatch",len(samples),len(active),active[:4]))
        print("PASS",mode,"48 kHz stereo output",len(active),"active frames")
    print("PASS",mode,"firmware, guest read and desktop",hashlib.sha256(image).hexdigest(),flush=True)
