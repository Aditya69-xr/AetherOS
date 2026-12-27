"""Explicit live test. Count CPython connection events, not system-wide packets."""
from pathlib import Path
import runpy
import sys

net = runpy.run_path(str(Path(__file__).resolve().parents[1] / "reader/network.py"))
provider = sys.argv[1]
youtube = sys.argv[2:] == ["--youtube"]
site = "www.youtube.com" if youtube else "example.com"
path = "/embed/jNQXAC9IVRw" if youtube else ""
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
fetch = net["fetch"]
resolve = net["resolve"]


def checked_resolve(ctx, chosen, host):
    assert chosen == provider and host == site and not seen
    ip = resolve(ctx, chosen, host)
    assert seen == expected
    expected.append((ip, 443))
    return ip


fetch.__globals__["resolve"] = checked_resolve
version, mime, page = fetch("https://" + site + path, provider)
assert not violations and seen == expected
assert version in ("TLSv1.2", "TLSv1.3") and (b"Me at the zoo" if youtube else b"Example Domain") in page
print("PASS", provider, version, "one resolver connection and one HTTPS site connection")
