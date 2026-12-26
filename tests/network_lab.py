"""Run a disposable guest with no notes, IPv6, host forwards or external access."""
import struct
import subprocess
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
lab = root / "target/link-lab"
cmd = [sys.argv[1], "-machine", "pc", "-accel", "tcg", "-m", "256M",
       "-display", "none", "-no-reboot", "-monitor", "none", "-serial", "none",
       "-debugcon", "stdio", "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
       "-netdev", "user,id=local,restrict=on,ipv6=off",
       "-device", "ne2k_isa,iobase=0x300,netdev=local,mac=52:54:00:12:34:56",
       "-object", "filter-dump,id=capture,netdev=local,file=link.pcap",
       "-drive", "file=target/aether/aether.img,format=raw,if=ide,snapshot=on"]
run = subprocess.run(cmd, cwd=lab, timeout=20, stdout=subprocess.PIPE)
if run.returncode != 3 or run.stdout != b"LINK_OK":
    raise RuntimeError((run.returncode, run.stdout))
data = (lab/"link.pcap").read_bytes()
assert len(data) >= 24 and struct.unpack_from("<I",data)[0] == 0xa1b2c3d4
assert struct.unpack_from("<I",data,20)[0] == 1
offset = 24
local = bytes.fromhex("525400123456")
router = bytes.fromhex("52550a000202")
guest = bytes([10,0,2,15])
gateway = bytes([10,0,2,2])
arp = bytes.fromhex("080600010800060400")
for expected in [b"\xff"*6+local+arp+b"\x01"+local+guest+bytes(6)+gateway,
                 local+router+arp+b"\x02"+router+gateway+local+guest]:
    _,_,size,total = struct.unpack_from("<IIII",data,offset)
    offset += 16
    frame = data[offset:offset+size]
    assert 42 <= size <= 64 and len(frame)==size==total and frame[:42]==expected, frame.hex()
    offset += size
assert offset == len(data), "unexpected network traffic"
print("PASS guest Ethernet send/receive, one local ARP exchange, no additional packets")
