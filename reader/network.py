"""One HTTPS document, no automatic navigation. Run via the isolated launcher."""
import hashlib
import http.client
import ipaddress
import json
from pathlib import Path
import re
import socket
import ssl
import sys
import sysconfig
from urllib.parse import urlsplit

BUNDLE = "2ef52ad56b4803e264045c915e55c236cbfa045b84b81efefc218a19eb44bd2b"
RESOLVERS = {
    "cloudflare": ("cloudflare-dns.com", "1.1.1.1", "/dns-query"),
    "google": ("dns.google", "8.8.8.8", "/resolve"),
}


def policy(url):
    if not (0 < len(url) <= 96 and re.fullmatch(r"https://[a-z0-9.-]+(?:/[a-zA-Z0-9._~/-]*)?", url)):
        raise ValueError("address")
    target = urlsplit(url)
    labels = target.netloc.split(".")
    if len(labels) < 2 or not re.fullmatch("[a-z]{2,24}", labels[-1]):
        raise ValueError("hostname")
    if labels[-1] in {"localhost", "local", "lan", "home", "internal", "corp", "onion",
                      "test", "invalid", "example", "arpa", "alt"}:
        raise ValueError("reserved domain")
    if any(not part or part.startswith(("-", "xn--")) or part.endswith("-") or
           len(part) > 63 for part in labels):
        raise ValueError("label")
    if target.path.startswith("//") or any(x in (".", "..") for x in target.path.split("/")):
        raise ValueError("path")
    return target.netloc, target.path or "/"


def public(ip):
    if type(ip) is not str:
        raise ValueError("invalid address type")
    address = ipaddress.IPv4Address(ip)
    if not address.is_global or address.is_multicast or address.is_reserved:
        raise ValueError("non-public answer")
    return str(address)


def context():
    bundle = Path(sysconfig.get_path("purelib"), "certifi", "cacert.pem").read_bytes()
    if hashlib.sha256(bundle).hexdigest() != BUNDLE:
        raise ValueError("unexpected trust bundle")
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    ctx.hostname_checks_common_name = False
    ctx.load_verify_locations(cadata=bundle.decode("ascii"))
    return ctx


def get(ctx, host, ip, path, accept, limit):
    # Connect once to the verified numeric answer. Preserve the original TLS
    # hostname and Host. Do not consult system DNS, PAC or proxy settings.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as raw:
        raw.settimeout(5)
        raw.connect((public(ip), 443))
        with ctx.wrap_socket(raw, server_hostname=host) as stream:
            packet = (f"GET {path} HTTP/1.1\r\nHost: {host}\r\nAccept: {accept}\r\n"
                      "Accept-Encoding: identity\r\nConnection: close\r\n\r\n")
            stream.sendall(packet.encode("ascii"))
            with http.client.HTTPResponse(stream) as response:
                response.begin()
                headers = response.headers
                if (headers.defects or len(headers.get_all("Content-Encoding", [])) > 1 or
                        len(headers.get_all("Transfer-Encoding", [])) > 1 or
                        headers.get("Transfer-Encoding", "chunked").lower() != "chunked"):
                    raise ValueError("unsupported response framing")
                length = headers.get("Content-Length")
                if length is not None and (not re.fullmatch("[0-9]{1,8}", length) or int(length) > limit):
                    raise ValueError("invalid response length")
                if response.status != 200:
                    raise ValueError("redirect or status")
                mime = headers.get_content_type()
                if len(headers.get_all("Content-Type", [])) != 1 or mime not in accept.split(", "):
                    raise ValueError("content type")
                if headers.get("Content-Encoding", "identity") != "identity" or "Content-Disposition" in headers:
                    raise ValueError("unsupported encoding or attachment")
                if len(headers.get_all("Content-Length", [])) > 1 or (
                        "Transfer-Encoding" in headers and "Content-Length" in headers):
                    raise ValueError("ambiguous size")
                body = response.read(limit + 1)
                if len(body) > limit or (response.length is not None and response.length != 0):
                    raise ValueError("size")
                return stream.version(), mime, body


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate resolver field")
        result[key] = value
    return result


def dns_name(raw):
    if type(raw) is not str or not raw.isascii():
        raise ValueError("invalid DNS name")
    name = raw.removesuffix(".").lower()
    if len(name) > 253 or any(not re.fullmatch(r"[a-z0-9_](?:[a-z0-9_-]{0,61}[a-z0-9_])?", label)
                              for label in name.split(".")):
        raise ValueError("invalid DNS label")
    return name


def resolve(ctx, provider, host):
    name, ip, path = RESOLVERS[provider]
    _, _, body = get(ctx, name, ip, f"{path}?name={host}&type=A", "application/dns-json" if provider == "cloudflare" else "application/json", 16384)
    data = json.loads(body, object_pairs_hook=unique_fields)
    questions = data["Question"]
    if (type(data["Status"]) is not int or data["Status"] != 0 or data["TC"] is not False or
            not isinstance(questions, list) or len(questions) != 1 or
            not isinstance(questions[0], dict) or type(questions[0].get("type")) is not int or
            questions[0]["type"] != 1 or dns_name(questions[0].get("name")) != host):
        raise ValueError("resolver failure")
    owner = host
    answers = data["Answer"]
    if not isinstance(answers, list) or len(answers) > 128:
        raise ValueError("invalid DNS answer set")
    owners = {}
    for record in answers:
        if not isinstance(record, dict) or type(record.get("type")) is not int:
            raise ValueError("invalid DNS record")
        owners.setdefault(dns_name(record.get("name")), []).append(record)
    visited = set()
    for _ in range(9):
        if owner in visited:
            raise ValueError("DNS alias cycle")
        visited.add(owner)
        records = owners.get(owner, [])
        addresses = [public(r["data"]) for r in records if r["type"] == 1]
        aliases = [dns_name(r.get("data")) for r in records if r["type"] == 5]
        if addresses and aliases:
            raise ValueError("ambiguous DNS owner")
        if addresses:
            return addresses[0]
        if len(aliases) != 1:
            break
        owner = aliases[0]
    raise ValueError("no public address")


class ConnectionGuard:
    """One TCP connection per explicit permit in this single-use worker."""
    def __init__(self):
        self.allowed = None

    def permit(self, address):
        if self.allowed is not None:
            raise PermissionError("previous connection was not consumed")
        self.allowed = (public(address), 443)

    def __call__(self, event, args):
        if event == "socket.connect":
            expected, self.allowed = self.allowed, None
            if expected is None or args[1] != expected:
                raise PermissionError("unexpected destination")
        elif event.startswith("socket.") and event not in {"socket.__new__"}:
            raise PermissionError("unexpected socket operation")


def fetch(url, provider):
    host, path = policy(url)
    guard = ConnectionGuard()
    sys.addaudithook(guard)
    ctx = context()
    guard.permit(RESOLVERS[provider][1])
    ip = resolve(ctx, provider, host)
    guard.permit(ip)
    # Explicit video URLs request metadata only. Never fetch the iframe or thumbnail.
    video = re.fullmatch(r"/(?:embed|shorts)/([A-Za-z0-9_-]{11})", path)
    if host == "www.youtube.com" and video:
        endpoint = "/oembed?url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D" + video[1] + "&format=json"
        return get(ctx, host, ip, endpoint, "application/json", 16384)
    return get(ctx, host, ip, path, "text/html, text/plain", 524288)


if __name__ == "__main__":
    try:
        if sys.argv[1] == "check":
            context()
            sys.exit(0)
        url = sys.stdin.buffer.read(97).decode("ascii")
        version, mime, page = fetch(url, sys.argv[1])
        sys.stdout.buffer.write(f"{version}|{mime}\n".encode("ascii") + page)
    except Exception:
        sys.exit(1)
