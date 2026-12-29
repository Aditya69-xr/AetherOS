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


def hello(random=b"A"*32, key=b"B"*32, suite=0x1301, version=0x304, extra=b""):
    sni = field(b"\0"+field(name))
    share = field(pack(">H", 29)+field(key))
    extensions = b"".join(pack(">H", kind)+field(data) for kind, data in (
        (0, sni), (43, field(pack(">H", version), 1)), (51, share)))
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
for bad in [hello(key=b"B"), hello(random=bytes(32)), hello(suite=0xff),
            hello(suite=0x2f), hello(version=0x303),
            *(hello(extra=pack(">HH", kind, 0)) for kind in (0, 41, 42, 43, 51))]:
    reject(bad)
observe(bytearray(good))
reject(hello(random=b"C"*32))
reject(hello(key=b"D"*32))
observe(hello(random=b"C"*32, key=b"D"*32))
print("PASS capture controls including", len(good), "truncations and independent reuse checks")
