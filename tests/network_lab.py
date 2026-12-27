"""Private Ethernet peer for the kernel TCP fixture. No routing or forwarding."""
import socket
import struct
import subprocess
import sys
from pathlib import Path

lab = Path(__file__).resolve().parents[1] / "target/link-lab"
local = bytes.fromhex("525400123456")
router = bytes.fromhex("52550a000202")
guest = bytes([10, 0, 2, 15])
gateway = bytes([10, 0, 2, 2])
arp = bytes.fromhex("080600010800060400")
query = b"\xff"*6 + local + arp + b"\x01" + local + guest + b"\xff"*6 + gateway
reply = local + router + arp + b"\x02" + router + gateway + local + guest


def checksum(data):
    data += bytes(len(data) % 2)
    total = sum(v for v, in struct.iter_unpack("!H", data))
    while total >> 16:
        total = (total & 65535) + (total >> 16)
    return 65535 - total


def segment(seq, ack, flags, payload=b""):
    tcp = struct.pack("!HHIIBBHHH", 8043, 49500, seq, ack, 80, flags, 4096, 0, 0) + payload
    pseudo = gateway + guest + struct.pack("!HH", 6, len(tcp))
    tcp = tcp[:16] + struct.pack("!H", checksum(pseudo + tcp)) + tcp[18:]
    ip = struct.pack("!BBHHHBBH", 69, 0, 20+len(tcp), 1, 0, 64, 6, 0) + gateway + guest
    ip = ip[:10] + struct.pack("!H", checksum(ip)) + ip[12:]
    return local + router + b"\x08\x00" + ip + tcp


def parse(frame):
    assert frame[:14] == router + local + b"\x08\x00", frame.hex()
    ip = frame[14:]
    assert ip[0] == 69 and ip[9] == 6 and ip[12:20] == guest + gateway
    assert checksum(ip[:20]) == 0 and not int.from_bytes(ip[6:8], "big") & 0x3fff
    length = int.from_bytes(ip[2:4], "big")
    assert 40 <= length <= len(ip)
    tcp = ip[20:length]
    assert checksum(guest + gateway + struct.pack("!HH", 6, len(tcp)) + tcp) == 0
    src, dst, seq, ack, offset, flags = struct.unpack_from("!HHIIBB", tcp)
    assert (src, dst) == (49500, 8043) and 20 <= offset // 4 <= len(tcp)
    return seq, ack, flags, tcp[offset // 4:]


def capture(path, expected):
    data = path.read_bytes()
    assert struct.unpack_from("<I", data)[0] == 0xa1b2c3d4
    assert struct.unpack_from("<I", data, 20)[0] == 1
    offset = 24
    for frame in expected:
        _, _, size, total = struct.unpack_from("<IIII", data, offset)
        offset += 16
        assert data[offset:offset+size] == frame and len(frame) == size == total
        offset += size
    assert offset == len(data), "unexpected network traffic"


def exercise(conn, frames, mode):
    def send(frame):
        frame = frame.ljust(60, b"\0")
        conn.sendall(struct.pack("!I", len(frame)) + frame)
        frames.append(frame)

    stream = conn.makefile("rb")

    def read():
        size, = struct.unpack("!I", stream.read(4))
        assert 60 <= size <= 1514
        frame = stream.read(size)
        frames.append(frame)
        return frame

    assert read() == query.ljust(60, b"\0")
    send(reply)
    seq, _, flags, payload = parse(read())
    assert flags == 2 and not payload
    ack = (seq + 1) % 2**32
    send(segment(1000, ack, 18))
    for _ in range(3):
        seq, pos, flags, payload = parse(read())
        assert seq == ack and pos == 1001 and flags in (16, 24)
        if payload:
            break
    assert payload == b"AETHER/1"
    ack = (ack + len(payload)) % 2**32
    if mode == "checksum":
        damaged = bytearray(segment(pos, ack, 24, b"wrong"))
        damaged[-1] ^= 1
        send(bytes(damaged))
    body = bytes(i % 251 for i in range(32768))
    if mode == "invalid":
        send(segment(pos, ack, 24, b"wrong"))
        return
    if mode == "short":
        send(segment(pos, ack, 25, body[:15]))
        return
    for i in range(0, len(body), 1024):
        block = body[i:i+1024]
        send(segment(pos, ack, 24, block))
        pos += len(block)
        seq, end, flags, payload = parse(read())
        assert (seq, end, flags, payload) == (ack, pos, 16, b""), (seq,end,flags,payload)
    if mode == "oversize":
        send(segment(pos, ack, 25, b"x"))
        return
    send(segment(pos, ack, 17))
    for _ in range(2):
        seq, end, flags, payload = parse(read())
        assert seq == ack and end == pos+1 and not payload and flags in (16, 17)
        if flags == 17:
            break
    assert flags == 17
    send(segment(pos+1, (ack+1) % 2**32, 16))


def run(mode, expected):
    path = lab / f"link-{mode}.pcap"
    path.unlink(missing_ok=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(10)
        port = listener.getsockname()[1]
        cmd = [sys.argv[1], "-machine", "pc", "-accel", "tcg", "-m", "4096M",
               "-display", "none", "-no-reboot", "-monitor", "none", "-serial", "none",
               "-debugcon", "stdio", "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
               "-netdev", f"socket,id=local,connect=127.0.0.1:{port}",
               "-device", "ne2k_isa,iobase=0x300,netdev=local,mac=52:54:00:12:34:56",
               "-object", f"filter-dump,id=capture,netdev=local,file={path.name}",
               "-drive", "file=target/aether/aether.img,format=raw,if=ide,snapshot=on"]
        frames = []
        with subprocess.Popen(cmd, cwd=lab, stdout=subprocess.PIPE) as vm:
            try:
                conn, _ = listener.accept()
                with conn:
                    conn.settimeout(8)
                    exercise(conn, frames, mode)
                    status, _ = vm.communicate(timeout=8)
                    assert vm.returncode == 3 and status == expected, status
            except BaseException:
                vm.kill()
                print(vm.communicate(), len(frames))
                raise
    capture(path, frames)
    try:
        capture(path, frames[:-1])
    except AssertionError:
        pass
    else:
        raise RuntimeError("extra frame went unnoticed")
    print("PASS", mode, expected, len(frames), "frames verified")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    run("stream", b"TCP_OK")
    run("checksum", b"TCP_OK")
    run("oversize", b"invalid data")
    run("short", b"short reply")
    run("invalid", b"invalid data")
