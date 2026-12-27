"""Offline checks for the helper. Run with python -I -B -S tests/reader_policy.py."""
import io
import json
from pathlib import Path
import random
import runpy
import socket
import ssl
import unittest
from unittest.mock import MagicMock, patch

ROOT = Path(__file__).resolve().parents[1]
net, view, launcher = [runpy.run_path(str(ROOT / "reader" / (name + ".py")))
                       for name in ("network", "extract", "launch")]
URL = "https://example.com"


class Policy(unittest.TestCase):
    def test_youtube_preview(self):
        url = "https://www.youtube.com/embed/jNQXAC9IVRw"
        mime = "application/json"
        item = dict(type="video", provider_name="YouTube", title="Hello|\nWorld",
                    author_name="Ada", html="<iframe src='https://bad.invalid'>",
                    thumbnail_url="https://bad.invalid")
        body = json.dumps(item).encode()
        preview = view["extract"](url, mime, body)
        self.assertTrue(preview.startswith("Hello World|YouTube preview"))
        self.assertEqual(preview.count("|"), 1)
        self.assertNotIn("bad.invalid", preview)
        for address, raw in [(url + "a", body), (URL, body), (url, body + b" "*16384),
                             (url, b'{"type":"other",'+body[1:]), (url, b"[]"),
                             (url, json.dumps(dict(item, title=[])).encode())]:
            with self.assertRaises(ValueError):
                view["extract"](address, mime, raw)
        doc = launcher["document"]
        with patch.dict(doc.__globals__, child=MagicMock(return_value=b"TLSv1.3|application/json\n"+body)):
            self.assertEqual(doc(URL.encode(), "google"), b"DENIED")

    def test_mutated_video_metadata(self):
        url = "https://www.youtube.com/shorts/jNQXAC9IVRw"
        seed = json.dumps(dict(type="video", provider_name="YouTube", title="Hello",
                               author_name="Sample", html="<iframe />")).encode()
        rng = random.Random(913)
        for _ in range(1000):
            mutation = bytearray(seed)
            position = rng.randrange(len(seed))
            mutation[position:position+rng.randrange(4)] = rng.randbytes(rng.randrange(8))
            try:
                text = view["extract"](url, "application/json", bytes(mutation))
            except ValueError:
                continue
            self.assertRegex(text, r"^[ -~]{1,300}$")
            self.assertEqual(text.count("|"), 1)

    def test_addresses(self):
        self.assertEqual(net["policy"](URL), ("example.com", "/"))
        for bad in ["http://example.com", "file:///a", "https://127.0.0.1", "https://localhost",
                    "https://site.local", "https://a@b.org", "https://xn--x.com",
                    *(URL + x for x in [":443", "/../x", "?q=x", "#x", "//x", "\n", "/%20", "/"*98])]:
            with self.assertRaises(ValueError):
                net["policy"](bad)
        for ip in ["0.0.0.0", "127.0.0.1", "169.254.169.254", "10.1.1.1", "100.64.1.1",
                   "192.168.0.2", "172.16.1.1", "224.1.2.3", "::1"]:
            with self.assertRaises(ValueError):
                net["public"](ip)

    def test_permits(self):
        guard = net["ConnectionGuard"]()
        for event in ("socket.getaddrinfo", "socket.connect", "socket.sendto", "socket.bind"):
            with self.assertRaises(PermissionError):
                guard(event, (None, ("1.1.1.1",443)))
        guard.permit("1.1.1.1")
        guard("socket.connect", (None, ("1.1.1.1",443)))
        with self.assertRaises(PermissionError):
            guard("socket.connect", (None, ("1.1.1.1",443)))
        guard.permit("1.1.1.1")
        with self.assertRaises(PermissionError):
            guard("socket.connect", (None, ("8.8.8.8",443)))
        with self.assertRaises(ValueError):
            guard.permit("127.0.0.1")

    def test_dns(self):
        q = dict(type=1, name="example.com.")
        packet = dict(Question=[q], Status=0, TC=False,
                      Answer=[dict(q, data="1.1.1.1"), dict(q, data="127.0.0.1")])
        resolve = net["resolve"]
        with patch.dict(resolve.__globals__, get=lambda *a: (None, None, json.dumps(packet))):
            with self.assertRaises(ValueError):
                resolve(None, "google", "example.com")
            packet["Answer"].pop()
            self.assertEqual(resolve(None, "cloudflare", "example.com"), "1.1.1.1")
            with self.assertRaises(ValueError):
                resolve(None, "google", "other.com")

    def test_resolver_ambiguity(self):
        resolve = net["resolve"]
        question = dict(type=1, name="example.com.")
        address = dict(question, data="1.1.1.1")
        alias = dict(question, type=5, data="example.com.")
        for answers in ([alias], [alias, address]):
            raw = json.dumps(dict(Question=[question], Status=0, TC=False, Answer=answers))
            with patch.dict(resolve.__globals__, get=lambda *args: (None,None,raw)):
                with self.assertRaises(ValueError):
                    resolve(None, "cloudflare", "example.com")
        with self.assertRaises(ValueError):
            net["unique_fields"]([("Status",0),("Status",1)])

    def test_dns_types_and_names(self):
        resolve = net["resolve"]
        q = dict(type=1, name="example.com.")
        a = dict(type=1, name="cdn.example.com.", data="1.1.1.1")
        alias = dict(type=5, name="EXAMPLE.COM.", data="CDN.Example.com")

        def lookup(question, *records):
            raw = json.dumps(dict(Question=[question], Status=0, TC=False, Answer=records))
            with patch.dict(resolve.__globals__, get=lambda *args: (None, None, raw)):
                return resolve(None, "cloudflare", "example.com")

        self.assertEqual(lookup(q, alias, a), "1.1.1.1")
        for value in [True, 1.0, "1", None]:
            with self.assertRaises(ValueError):
                lookup(dict(q, type=value), alias, a)
            with self.assertRaises(ValueError):
                lookup(q, alias, dict(a, type=value))
        for value in ["example.com..", ".example.com", "a..b", "x"*64, "a/b",
                      "a\x00.b", "a.\u212a", None, 123]:
            with self.assertRaises(ValueError):
                lookup(q, dict(alias, data=value), dict(a, name=value))

    def test_trust(self):
        ctx = net["context"]()
        self.assertTrue(ctx.check_hostname)
        self.assertEqual(ctx.verify_mode, ssl.CERT_REQUIRED)
        self.assertGreaterEqual(ctx.minimum_version, ssl.TLSVersion.TLSv1_2)
        with patch.object(Path, "read_bytes", return_value=b"changed"), self.assertRaises(ValueError):
            net["context"]()

    def test_http(self):
        ctx = MagicMock()
        stream = ctx.wrap_socket.return_value.__enter__.return_value

        def read(status=200, extra=b"", body=b"abc"):
            stream.makefile.return_value = io.BytesIO(
                b"HTTP/1.1 %d reply\r\nContent-Type: text/html\r\n" % status + extra + b"\r\n" + body)
            return net["get"](ctx, "example.com", "1.1.1.1", "/", "text/html", 3)

        with patch.object(socket, "socket") as sock:
            self.assertEqual(read()[2], b"abc")
            raw = sock.return_value.__enter__.return_value
            raw.connect.assert_called_once_with(("1.1.1.1", 443))
            ctx.wrap_socket.assert_called_once_with(raw, server_hostname="example.com")
            stream.sendall.assert_called_once_with(
                b"GET / HTTP/1.1\r\nHost: example.com\r\nAccept: text/html\r\n"
                b"Accept-Encoding: identity\r\nConnection: close\r\n\r\n")
            for params in [dict(extra=b"Content-Length: +3\r\n"),
                           dict(extra=b"Transfer-Encoding: other\r\n"),
                           dict(extra=b"Content-Encoding: identity\r\nContent-Encoding: gzip\r\n"),
                           dict(status=302), dict(body=b"1234"),
                           dict(extra=b"Content-Disposition: attachment\r\n"),
                           dict(extra=b"Content-Type: application/pdf\r\n"),
                           dict(extra=b"Content-Length: 4\r\n"),
                           dict(extra=b"Content-Encoding: gzip\r\n")]:
                with self.assertRaises(ValueError):
                    read(**params)

    def test_content(self):
        extract = view["extract"]
        data = (b"<title>A</title>nav<main>Text<script>bad</script><form>bad</form>"
                b"<img src='/auto'><a href='/next'>next</a><a href='http://bad.org'>x</a></main>")
        self.assertEqual(extract(URL, "text/html", data), "A|Text next x|" + URL + "/next")
        rng = random.Random(12)
        for _ in range(600):
            blob = rng.randbytes(rng.randrange(1024))
            page = extract(URL, "text/html", b"<main>" + blob)
            self.assertRegex(page, r"^[ -~]{1,5700}$")
            self.assertLessEqual(len(page.split("|")), 8)

    def test_video_fails_closed(self):
        doc = launcher["document"]
        child = MagicMock(side_effect=ValueError("size"))
        with patch.dict(doc.__globals__, child=child):
            self.assertEqual(doc(b"https://www.youtube.com","google"),b"VIDEO_UNAVAILABLE")
            child.assert_called_once_with("network.py","google",b"https://www.youtube.com",14)

    def test_batch_transport(self):
        bridge = launcher["bridge"]
        request = b"GX3 1 https://example.com\n"
        for length in [1, *range(7, 24), 5800]:
            reply = b"x"*length
            frame = b"GX3 1 %d " % length + reply + b"\n"
            vm = MagicMock()
            vm.stdin = io.BytesIO()
            vm.stdout = io.BytesIO(request + b"+"*((len(frame)-1)//8) + b"!")
            bridge(vm, "cloudflare", lambda *_: reply)
            self.assertEqual(vm.stdin.getvalue(), frame)
        for reply in (b"bad\nline", b"x"*5801, b"", b"\x00"):
            vm.stdout = io.BytesIO(request)
            with self.assertRaises(ValueError):
                bridge(vm, "cloudflare", lambda *_: reply)
        vm.stdout = io.BytesIO(request + b"?")
        with self.assertRaises(ValueError):
            bridge(vm, "cloudflare", lambda *_: b"DENIED")

    def test_transport(self):
        args = launcher["machine"]("google")
        self.assertEqual(args[args.index("-nic")+1], "none")
        self.assertEqual(args.count("-drive"), 1)
        self.assertIn("snapshot=on", args[args.index("-drive")+1])
        vm = MagicMock()
        line = b"GX1 1 https://example.com\n"
        reply = b"GX1 1 DENIED\n"
        vm.stdout = io.BytesIO(line + b"+"*(len(reply)-1) + b"!" + line)
        vm.stdin = io.BytesIO()
        handler = MagicMock(return_value=b"DENIED")
        with self.assertRaises(ValueError):
            launcher["bridge"](vm, "google", handler)
        handler.assert_called_once_with(URL.encode(), "google")
        self.assertEqual(vm.stdin.getvalue(), reply)


if __name__ == "__main__":
    unittest.main()
