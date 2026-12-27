from pathlib import Path
import runpy
import struct
import sys

ether = runpy.run_path(str(Path(__file__).with_name("network_lab.py")))
client, server = ether["local"], ether["router"]
guest, peer = ether["guest"], ether["gateway"]
checksum = ether["checksum"]


def frames(path):
    data = path.read_bytes()
    assert data[:4] == bytes.fromhex("d4c3b2a1") and data[20:24] == b"\x01\0\0\0"
    offset = 24
    result = []
    while offset < len(data):
        size, total = struct.unpack_from("<II", data, offset+8)
        offset += 16
        payload = data[offset:offset+size]
        offset += size
        if offset == 44 and size == 4 and total == 60 and payload == bytes(4):
            continue  # VirtualBox initial trace marker
        assert 60 <= size <= 1514 and size == total == len(payload)
        result.append(payload)
    return result


def verify(packets, reader=False, port=49500):
    assert len(packets) >= 8
    assert packets[:2] == [ether[k].ljust(60, b"\0") for k in ("query", "reply")]
    flows = {client: (server, guest, peer, port, 8043), server: (client, peer, guest, 8043, port)}
    streams = {client: bytearray(), server: bytearray()}
    seq = {}
    finished = set()
    for index, frame in enumerate(packets[2:]):
        src = frame[6:12]
        assert src in flows
        dst, a, b, sp, dp = flows[src]
        assert frame[:6] == dst and frame[12:14] == b"\x08\x00"
        ip = frame[14:]
        assert ip[0] == 69 and ip[9] == 6 and ip[12:20] == a+b
        assert checksum(ip[:20]) == 0 and not int.from_bytes(ip[6:8],"big") & 0x3fff
        size = int.from_bytes(ip[2:4],"big")
        assert 40 <= size <= len(ip) and not any(ip[size:])
        tcp = ip[20:size]
        assert checksum(a+b+struct.pack("!HH",6,len(tcp))+tcp) == 0
        sport, dport, start, ack, header, flags = struct.unpack_from("!HHIIBB", tcp)
        assert (sport, dport) == (sp, dp) and 20 <= header//4 <= len(tcp)
        body = tcp[header//4:]
        if index < 2:
            assert (src, flags) == [(client, 2), (server, 18)][index] and not body
            assert ack == seq.get(dst, 0)
            seq[src] = start+1
            continue
        assert flags in (16, 17, 24, 25)
        assert ack <= seq[dst]
        if finished == {client,server}:
            assert index == len(packets)-3 and src == server
            assert flags == 16 and not body and ack == seq[dst]
        # TCP may repeat a zero-window probe byte when the window reopens.
        if start != seq[src]:
            assert src == server and start == seq[src]-1 and body
            assert body[:1] == streams[src][-1:]
            body = body[1:]
        assert not (src in finished and (body or flags & 1))
        streams[src].extend(body)
        seq[src] += len(body)+(flags & 1)
        if flags & 1:
            finished.add(src)
    assert finished == {server, client} and packets[-1][6:12] == server
    assert flags == 16 and ack == seq[client]
    if reader:
        assert streams[client] == b"GET aether://lab\n"
        protocol, length, document = streams[server].split(b" ",2)
        assert protocol == b"GX-LAB/1" and int(length) == len(document) == 271
        assert document == (
            b"Hello from the second Aether guest|This document crossed a VirtualBox internal switch. "
            b"Gxsink opened a TCP connection through the PCnet driver and requested this page from "
            b"an independent Aether server. No Windows web helper was used. This lab carries synthetic text only."
        )
    else:
        assert streams[client] == b"AETHER/1"
        assert streams[server] == bytes(i%251 for i in range(32768))


def verify_session(packets, reader):
    if not reader:
        verify(packets)
        return
    # The desktop keeps the ARP cache between navigations. Check both
    # connections independently, including the new source port.
    starts = [i for i, p in enumerate(packets)
              if p[6:12] == client and p[12:14] == b"\x08\x00" and p[47] == 2]
    assert len(starts) == 2 and starts[0] == 2
    verify(packets[:starts[1]], True)
    verify(packets[:2] + packets[starts[1]:], True, 49501)


def check(folder, reader=False):
    if not __debug__:
        raise RuntimeError("assertions required")
    packets = frames(folder/"client.pcap")
    other = frames(folder/"server.pcap")
    # Crossed packets may differ in time order between NICs.
    for src in (client, server):
        assert [p for p in packets if p[6:12]==src] == [p for p in other if p[6:12]==src]
    verify_session(packets, reader)
    verify_session(other, reader)
    for invalid in (packets[:-1], packets+[packets[-1]], packets+[packets[2]], packets+[bytes(60)]):
        try:
            verify_session(invalid, reader)
        except AssertionError:
            continue
        raise RuntimeError("unexpected traffic accepted")
    print("PASS",len(packets),"frames each,", "two Gxsink TCP requests" if reader else "32 KiB over one native TCP connection")


if __name__ == "__main__":
    check(Path(sys.argv[1]), "--reader" in sys.argv)
