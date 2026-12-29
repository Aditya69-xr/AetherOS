"""Offline negative controls for the guest traffic checker. No sockets or secrets."""
from pathlib import Path
from runpy import run_path
from struct import pack

if not __debug__:
    raise RuntimeError("assertions required")
checks = run_path(str(Path(__file__).with_name("native_capture.py")))
name = b"example.org"


def field(value, width=2):
    return len(value).to_bytes(width, "big") + value


def hello(random=b"A"*32, key=b"B"*32, suite=0x1301, version=0x304, extra=b"", alpn=b"http/1.1", group=29):
    sni = field(b"\0"+field(name))
    share = field(pack(">H", group)+field(key))
    extensions = b"".join(pack(">H", kind)+field(data) for kind, data in (
        (0, sni), (16, field(field(alpn, 1))), (43, field(pack(">H", version), 1)), (51, share)))
    body = b"\x03\x03"+random+b"\0"+field(pack(">H", suite))+b"\x01\0"+field(extensions+extra)
    return b"\x01"+field(body, 3)


randoms, shares = set(), set()


def observe(data, host=name):
    checks["check_fresh"](data, host, randoms, shares)


def reject(data, host=name):
    try:
        observe(data, host)
    except AssertionError:
        return
    raise RuntimeError("accepted invalid capture")


good = hello()
for end in range(len(good)):
    reject(good[:end])
reject(good, b"other.example")
reject(good+b"\0")
for bad in [hello(key=b"B"*97, group=24), hello(key=b"B"), hello(random=bytes(32)), hello(suite=0xff),
            hello(suite=0x2f), hello(alpn=b"h2"), hello(alpn=b""), hello(version=0x303),
            *(hello(extra=pack(">HH", kind, 0)) for kind in (0, 41, 42, 43, 51))]:
    reject(bad)
observe(bytearray(good))
reject(hello(random=b"C"*32))
reject(hello(key=b"D"*32))
observe(hello(random=b"C"*32, key=b"D"*32))
print("PASS capture controls including", len(good), "truncations and independent reuse checks")


def record(kind, data):
    return pack(">BHH", kind, 0x303, len(data))+data


def stream(data, **opts):
    checks["check_records"](data, name, set(), set(), **opts)


first = record(22, good)
retry = record(22, hello(key=b"D"*32))
ccs = record(20, b"\x01")
opaque = record(23, bytes(40))
stream(first, held=True)
stream(first+ccs+retry, expired=True)
stream(first+ccs+retry+opaque*2)
stream(first+opaque*2)
for bad, options in [
    (first+opaque, dict(held=True)), (first+opaque*2, dict(expired=True)),
    (first+first+opaque*2, {}), (first+retry*2+opaque*2, {}),
    (first+ccs*2+opaque*2, {}), (first+opaque+retry+opaque, {}),
    (first+record(22, hello(random=b"E"*32, key=b"D"*32))+opaque*2, {}),
    (first+record(22, hello(key=b"D"*32, alpn=b"h2"))+opaque*2, {}),
    (first+opaque*2+b"\x16", {}), (first+opaque+opaque[:-1], {}),
    (first+opaque*2+record(22, good), {}), (first+record(21,b"test"), {}),
]:
    try:
        stream(bad, **options)
    except AssertionError:
        continue
    raise RuntimeError("invalid record sequence accepted")
print("PASS outbound TLS framing, retry and revoked-flow controls")
