"""Explicit live test. Count CPython connection events, not system-wide packets."""
from pathlib import Path
import runpy
import sys

net = runpy.run_path(str(Path(__file__).resolve().parents[1] / "reader/network.py"))
provider = sys.argv[1]
resolver = net["RESOLVERS"][provider][1]
expected = [(resolver, 443)]
seen = []
violations = []


def record(event, args):
    if event == "socket.connect":
        seen.append(args[1])
        if seen == expected[:len(seen)]:
            return
    elif event not in {"socket.getaddrinfo", "socket.gethostbyname", "socket.gethostbyaddr",
                       "socket.getnameinfo", "socket.sendto", "socket.sendmsg"}:
        return
    violations.append(event)
    raise PermissionError("unexpected connection or name lookup")


sys.addaudithook(record)
ctx = net["context"]()
assert not seen
ip = net["resolve"](ctx, provider, "example.com")
assert seen == expected
expected.append((ip, 443))
version, mime, page = net["get"](ctx, "example.com", ip, "/", "text/html, text/plain", 524288)
assert not violations and seen == expected
assert version in ("TLSv1.2", "TLSv1.3") and b"Example Domain" in page
print("PASS", provider, version, "one resolver connection and one HTTPS site connection")
