"""Cold boot Aether under QEMU with a single emulated AHCI or NVMe drive."""
import hashlib
from pathlib import Path
import subprocess
import tempfile
import time
import sys
if set(sys.argv[1:]).difference(('--large', '--audio', '--bad-fat', '--bad-mirror', '--moved', '--ambiguous', '--hybrid', '--attributes')):
    raise SystemExit("Unknown storage test option")
import struct
from zlib import crc32
import runpy
audio="--audio" in sys.argv
large="--large" in sys.argv
sectors=1 << 30 if large else 4224
negative="--bad-mirror" in sys.argv
bad_fat="--bad-fat" in sys.argv
hybrid="--hybrid" in sys.argv
attributes="--attributes" in sys.argv
if attributes and large:
    raise ValueError("attributes test uses the standard layout")
if sum((negative,bad_fat,hybrid,attributes))>1:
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
def large_fixture(disk, payload):
    """Create a 512 GiB sparse test file. No caller-selected device paths."""
    last = sectors - 1
    esp = 2048
    front = bytearray((esp+4096)*512)
    front[:512] = payload[:512]
    struct.pack_into("<I", front, 458, last)
    front[esp*512:] = payload[34*512:4130*512]
    struct.pack_into("<I", front, esp*512+28, esp)
    table = payload[1024:34*512]
    struct.pack_into("<QQ", table, 32, esp, esp+4095)
    front[1024:34*512] = table
    for current, mirror, start in [(1,last,2), (last,1,last-32)]:
        h = payload[512:1024] if current == 1 else payload[-512:]
        struct.pack_into("<I", h, 16, 0)
        struct.pack_into("<QQQQ", h, 24, current, mirror, 34, last-33)
        struct.pack_into("<Q", h, 72, start)
        struct.pack_into("<I", h, 88, crc32(table))
        struct.pack_into("<I", h, 16, crc32(h[:92]))
        if current == 1:
            front[512:1024] = h
        else:
            tail = table + h
    (folder/"front.bin").write_bytes(front)
    (folder/"tail.bin").write_bytes(tail)
    # Concatenate binary images. qemu-io write -s on Windows may translate
    # CRLF bytes inside the EFI payload, silently corrupting boot files.
    gap = sectors*512-len(front)-len(tail)
    tool = qemu/"qemu-img.exe"
    subprocess.run([tool,"create","-q","-f","qcow2","gap.qcow2",str(gap)],
                   cwd=folder,check=True)
    subprocess.run([tool,"convert","-O","qcow2","front.bin","gap.qcow2","tail.bin",disk.name],
                   cwd=folder,check=True)
    for part,offset in [("front",0),("tail",last-32)]:
        expected=(folder/(part+".bin")).read_bytes()
        subprocess.run([tool,"dd","-f","qcow2","-O","raw","if="+disk.name,"of=verify.raw",
                        "bs=512",f"skip={offset}",f"count={offset+len(expected)//512}"],
                       cwd=folder,check=True)
        if (folder/"verify.raw").read_bytes()!=expected:
            raise RuntimeError("incorrect disk bytes at "+part)


slot = 11 if "--moved" in sys.argv else 5
ambiguous = "--ambiguous" in sys.argv
if ambiguous and (negative or bad_fat or hybrid or attributes):
    raise ValueError("select a single negative test")
for mode,devices in [
    ("AHCI",["-device",f"ich9-ahci,id=ssd,addr={slot:02x}.0","-device","ide-hd,drive=test,bus=ssd.0"]),
    ("NVME",["-device",f"nvme,drive=test,serial=AETHERLAB,addr={slot:02x}.0"]),
]:
    if ambiguous:
        devices.extend(["-device","ich9-ahci,id=unused,addr=0c.0"])
    log=folder/(mode+".log")
    disk=folder/(mode+".img")
    payload=bytearray(image)
    if attributes:
        # Matching mirrors and fresh CRCs must not mask an unsupported attribute.
        for header,table in [(512,1024),(len(payload)-512,len(payload)-33*512)]:
            payload[table+48]=1
            struct.pack_into("<I",payload,header+88,crc32(payload[table:table+16384]))
            struct.pack_into("<I",payload,header+16,0)
            struct.pack_into("<I",payload,header+16,crc32(payload[header:header+92]))
        try:
            check(payload,kernel,lab=True)
        except ValueError as e:
            if str(e)!="EFI partition":
                raise
        else:
            raise RuntimeError("host accepted partition attributes")
    if hybrid:
        # Stray metadata in a second MBR record. GPT remains valid.
        payload[462+1]=1
    if negative:
        # A valid CRC on each header must not hide mismatched disk identities.
        payload[-512+56]^=1
        struct.pack_into("<I",payload,len(payload)-512+16,0)
        struct.pack_into("<I",payload,len(payload)-512+16,crc32(payload[-512:-420]))
    if bad_fat:
        # Change only a high unused entry in the second FAT. The boot files
        # remain readable, so the guest must detect the mismatch independently.
        payload[(34+1+6)*512+3000]^=1
    if large:
        disk=disk.with_suffix(".qcow2")
        large_fixture(disk,payload)
    else:
        disk.write_bytes(payload)
        if disk.read_bytes()!=payload:
            raise RuntimeError("disk seed")
    before=hashlib.sha256(disk.read_bytes()).digest()
    fmt="qcow2" if large else "raw"
    cmd=[qemu/"qemu-system-x86_64.exe","-machine","pc,accel=tcg","-cpu","max","-m","4096","-smp","1",
         "-display","none","-vga","none","-device","VGA,vgamem_mb=4,xres=1280,yres=800","-nic","none","-monitor","none","-no-reboot",
         "-serial","file:"+log.name,"-bios","uefi.fd","-drive","file="+disk.name+",if=none,id=test,format="+fmt+",snapshot=on",*devices]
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
                if b"No bootable option" in data or b"AETHER_READY" in data or b"AETHER_FAIL" in data:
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
    if hashlib.sha256(disk.read_bytes()).digest()!=before or source.read_bytes()!=image:
        raise RuntimeError("disk file changed")
    if ambiguous:
        if b"AETHER_FAIL ambiguous storage" not in data or any(tok in data for tok in (b"STORAGE_BAR",b"STORAGE_SECTORS",b"AETHER_READY")):
            raise RuntimeError(("ambiguous device accepted",mode,data[-400:]))
        print("PASS",mode,"refused ambiguous storage before controller setup")
        continue
    if f"STORAGE_SLOT {slot}".encode() not in data.splitlines():
        raise RuntimeError(("wrong PCI slot",mode,data[-500:]))
    if f"STORAGE_SECTORS {sectors}".encode() not in data.splitlines():
        raise RuntimeError(("device size mismatch",mode,data[-500:]))
    print("PASS",mode,"detected",sectors,"sectors")
    if attributes:
        if b"AETHER_FAIL EFI partition" not in data or b"FAT_EFI_OK" in data or b"AETHER_READY" in data:
            raise RuntimeError(("ignored unsupported partition flags",mode,data[-420:]))
        print("PASS",mode,"rejected partition flags with valid mirrored checksums")
        continue
    if hybrid:
        if b"AETHER_FAIL protective MBR" not in data or b"AETHER_READY" in data or b"FAT_EFI_OK" in data:
            raise RuntimeError(("ignored extra MBR entry",mode,data[-420:]))
        print("PASS",mode,"rejected extra MBR entry before filesystem access")
        continue
    if negative:
        if b"AETHER_FAIL GPT identity" not in data or b"AETHER_READY" in data or b"AUDIO_DMA_OK" in data:
            raise RuntimeError(("mirror mismatch was not rejected",mode,data[-350:]))
        print("PASS",mode,"rejected inconsistent GPT identity")
        continue
    if bad_fat:
        if b"AETHER_FAIL FAT mirrors" not in data or b"AETHER_READY" in data or b"AUDIO_DMA_OK" in data:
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
        # Trim only leading and trailing silence from the host sink.
        # Interior dropped, duplicated or reordered blocks must fail.
        pcm=memoryview(raw)[44:]
        first=next((i for i,(l,r) in enumerate(struct.iter_unpack("<hh",pcm)) if l or r),None)
        if first is None:
            raise RuntimeError("No active PCM")
        for index,(l,r) in enumerate(struct.iter_unpack("<hh",pcm[first*4:])):
            seq=index//960
            level=(2048+seq) if seq<400 else 0
            expected=level if index%48<24 else -level
            if (l,r)!=(expected,-expected):
                raise RuntimeError(("Stereo DMA mismatch",index,l,r,expected))
        if len(pcm)//4-first<400*960:
            raise RuntimeError(("Short PCM",len(pcm)//4-first))
        print("PASS",mode,"48 kHz stereo output, 400 ordered buffers, 384000 active frames")
    print("PASS",mode,"firmware, guest read and desktop",hashlib.sha256(image).hexdigest(),flush=True)
