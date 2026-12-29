"""Offline independent validation of the native Reader test's VM capture."""
import ipaddress
from pathlib import Path
import struct
import sys

CLIENT = bytes.fromhex("525400123456")
GUEST = bytes([10, 0, 2, 15])
GATEWAY = bytes([10, 0, 2, 2])
RESOLVER = bytes([1, 1, 1, 1])


def packets(raw):
    assert raw[:4] == bytes.fromhex("d4c3b2a1") and raw[20:24] == b"\x01\0\0\0"
    i = 24
    while i < len(raw):
        n, total = struct.unpack_from("<II", raw, i + 8)
        packet = raw[i+16:i+16+n]
        i += 16 + n
        if i == 44 and n == 4 and total == 60 and packet == bytes(4):
            continue
        assert 54 <= n == len(packet) == total <= 1514
        yield packet


def verify_diagnostics(raw):
    """Only public test sentinels. Never echo any matching data."""
    folded = raw.lower()
    for value in (b"example.com", b"example.org", b"youtube.com", b"jNQXAC9IVRw",
                  b"js 6*7", b"while(true)", b"123+333", b"private note sample", b"cat Build.txt", b"alpha beta", b"/tmp/count", b"123-7", b"127.0.0.1", b"recovered"):
        if value.lower() in folded:
            raise RuntimeError("private input in guest diagnostic output")


def verify_hello(hello, name):
    """Check complete, unfragmented guest ClientHellos against RFC 8446 section 4."""
    def take(count):
        nonlocal pos
        end = pos + count
        assert end <= len(hello), "short ClientHello"
        field = hello[pos:end]
        pos = end
        return field

    def number(width):
        return int.from_bytes(take(width), "big")

    pos = 0
    assert number(1) == 1 and number(3) == len(hello) - 4
    assert number(2) == 0x0303
    random = bytes(take(32))
    assert len(take(number(1))) <= 32
    suites = take(number(2))
    assert suites and len(suites) % 2 == 0
    assert any(suite != 0xff for (suite,) in struct.iter_unpack(">H", suites))
    for (suite,) in struct.iter_unpack(">H", suites):
        assert suite in (0x1301, 0x1302, 0x1303, 0xff)
    assert take(number(1)) == b"\0"
    size = number(2)
    assert size == len(hello) - pos
    extensions = {}
    while pos < len(hello):
        kind = number(2)
        assert kind not in extensions, "duplicate TLS extension"
        extensions[kind] = take(number(2))
    assert extensions.get(0) == struct.pack(">HBH", len(name)+3, 0, len(name)) + name
    assert extensions.get(16) == b"\x00\x09\x08http/1.1", "unexpected ALPN offer"
    assert extensions.get(43) == b"\x02\x03\x04", "TLS 1.3 only"
    assert not {41, 42}.intersection(extensions), "PSK or early data offered"
    # The pinned client sends one fresh share per connection. This checks
    # framing and reuse in this trace, not the mathematics of the key.
    share = extensions.get(51, b"")
    assert len(share) >= 7, "missing key share"
    size, group, length = struct.unpack_from(">HHH", share)
    assert size == len(share)-2 and length == len(share)-6
    assert length == {23: 65, 24: 97, 29: 32}.get(group), "unexpected key share format"
    return random, bytes(share[2:])


def check_fresh(hello, name, randoms, shares):
    random, share = verify_hello(hello, name)
    assert random != bytes(32) and random not in randoms, "reused or blank client random"
    assert share[:2] == bytes([0, 29]), "unexpected initial group"
    assert share not in shares, "reused TLS key share"
    randoms.add(random)
    shares.add(share)
    return random


def check_records(payload, name, randoms, shares, held=False, expired=False):
    """Validate guest record framing, including this client's HelloRetryRequest path."""
    pos = hellos = encrypted = 0
    compatibility = False
    while pos < len(payload):
        assert len(payload)-pos >= 5, "partial TLS record header"
        kind, version, size = struct.unpack_from(">BHH", payload, pos)
        assert version == 0x303 or (pos == 0 and version == 0x301)
        assert 0 < size <= (16640 if kind == 23 else 16384)
        end = pos+5+size
        assert end <= len(payload), "partial TLS record"
        data = payload[pos+5:end]
        if pos == 0:
            assert kind == 22
            initial = check_fresh(data, name, randoms, shares)
            hellos = 1
        elif held:
            raise AssertionError("record on revoked flow")
        elif kind == 20:
            assert not compatibility and not encrypted and data == bytes([1])
            compatibility = True
        elif kind == 22:
            assert hellos == 1 and not encrypted
            retry, share = verify_hello(data, name)
            assert retry == initial and share not in shares, "unexpected retry"
            shares.add(share)
            hellos += 1
        else:
            assert kind == 23 and size >= 17 and not expired
            encrypted += 1
        pos = end
    assert hellos and (held or expired or encrypted >= 2)
    return hellos - 1


def verify(raw, expired=False, google=False, cancel=False):
    if not __debug__:
        raise RuntimeError("assertions required")
    resolver=b"dns.google" if google else b"cloudflare-dns.com"
    address=bytes([8,8,8,8]) if google else RESOLVER
    expected = [resolver]*4 if cancel else [resolver]
    if cancel:
        expected.extend([b"example.org", resolver])
    if not expired:
        expected.extend([b"example.com", resolver, b"www.youtube.com"])
    connections = {}
    held=set()
    frames = 0
    for packet in packets(raw):
        frames += 1
        source = packet[6:12] == CLIENT
        assert source or packet[:6] == CLIENT
        if packet[12:14] == b"\x08\x06":
            assert packet[14:20] == bytes.fromhex("000108000604")
            assert packet[20:22] == (b"\0\1" if source else b"\0\2")
            assert packet[28:32] == (GUEST if source else GATEWAY)
            assert packet[38:42] == (GATEWAY if source else GUEST)
            continue
        assert packet[12:14] == b"\x08\x00"
        ip = packet[14:]
        assert ip[0] == 69 and ip[9] == 6 and not int.from_bytes(ip[6:8], "big") & 0x3fff
        n = int.from_bytes(ip[2:4], "big")
        assert 40 <= n <= len(ip)
        tcp = ip[20:n]
        sport, dport = struct.unpack_from(">HH", tcp)
        local, remote, port, service = ((ip[12:16], ip[16:20], sport, dport) if source else
                                        (ip[16:20], ip[12:16], dport, sport))
        assert local == GUEST and port >= 49152 and service == 443
        key = (port, remote)
        if key not in connections:
            assert source and tcp[13] == 2 and len(connections) < len(expected)
            if expected[len(connections)]==resolver:
                assert remote == address
            else:
                addr = ipaddress.IPv4Address(remote)
                assert addr.is_global and not addr.is_multicast and remote != address
            connections[key] = bytearray()
        offset = (tcp[12] >> 4) * 4
        assert 20 <= offset <= len(tcp)
        if source:
            assert key not in held, "guest transmitted again on a held resolver flow"
            payload=connections[key]
            payload.extend(tcp[offset:])
            if cancel and len(connections)<=3 and len(payload)>=5:
                if len(payload)>=5+int.from_bytes(payload[3:5],"big"):
                    held.add(key)
    assert len(connections) == len(expected)
    if cancel: assert len(held)==3
    randoms, shares = set(), set()
    retries = 0
    for index,(name, payload) in enumerate(zip(expected, connections.values())):
        retries += check_records(payload, name, randoms, shares, cancel and index < 3, expired)
        assert all(value not in payload for value in (b"GET ", b"/dns-query?", b"jNQXAC9IVRw"))
    print("TLS retries", retries)
    print("PASS", frames, "VM frames,", len(connections), "expected TLS flows, no other connections")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).read_bytes(), "--expired" in sys.argv, "--google" in sys.argv, "--cancel" in sys.argv)
