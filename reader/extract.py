"""Bounded text-only extraction. No active content or URL loading."""
import html.parser
import json
import re
import sys
from urllib.parse import urljoin, urlsplit, urldefrag


def clean(text, limit):
    text = re.sub(r"[^ -~]|[|]", " ", text)
    return " ".join(text.split())[:limit]


class Document(html.parser.HTMLParser):
    def __init__(self, base):
        super().__init__()
        self.base = base
        self.skip = None
        self.heading = False
        self.title = []
        self.body = []
        self.links = []
        self.in_main = False
        self.main = []

    def handle_starttag(self, tag, attrs):
        if self.skip:
            return
        if tag in {"script", "style", "template", "iframe", "noscript", "svg", "form", "object"}:
            self.skip = tag
        elif tag == "main":
            self.in_main = True
        elif tag == "title":
            self.heading = True
        elif tag == "a" and len(self.links) < 6:
            ref = dict(attrs).get("href")
            if ref and len(ref) <= 128 and not ref.startswith("#") and re.fullmatch(r"[a-zA-Z0-9:._~/-]+", ref):
                try:
                    target = urldefrag(urljoin(self.base, ref)).url
                    if (len(target) <= 96 and re.fullmatch(r"https://[a-z0-9.-]+(?:/[a-zA-Z0-9._~/-]*)?", target)
                            and target not in self.links and target.rstrip("/") != self.base.rstrip("/")):
                        self.links.append(target)
                except ValueError:
                    pass

    def handle_endtag(self, tag):
        if tag == self.skip:
            self.skip = None
        if tag == "main":
            self.in_main = False
        if tag == "title":
            self.heading = False

    def handle_data(self, data):
        if not self.skip:
            (self.title if self.heading else self.body).append(data)
            if self.in_main:
                self.main.append(data)


def extract(url, mime, data):
    if mime == "application/json":
        if len(data) > 16384 or not re.fullmatch(
                r"https://www[.]youtube[.]com/(?:embed|shorts)/[A-Za-z0-9_-]{11}", url):
            raise ValueError("metadata scope")

        def unique(pairs):
            result = dict(pairs)
            if len(result) != len(pairs):
                raise ValueError("duplicate field")
            return result

        item = json.loads(data.decode("utf-8"), object_pairs_hook=unique)
        if (not isinstance(item, dict) or item.get("type") != "video" or
                item.get("provider_name") != "YouTube" or
                not all(isinstance(item.get(field), str) for field in ("title", "author_name"))):
            raise ValueError("metadata")
        title = clean(item["title"], 64) or "YouTube video"
        author = clean(item["author_name"], 96) or "Unavailable"
        return (f"{title}|YouTube preview   /   Channel: {author}   /   "
                "Text only. Video and audio playback are unavailable in Aether.")
    text = data.decode("utf-8", errors="replace")
    doc = Document(url)
    if mime == "text/html":
        doc.feed(text)
        doc.close()
    elif mime == "text/plain":
        doc.body.append(text)
    else:
        raise ValueError("mime")
    title = clean(" ".join(doc.title), 64) or urlsplit(url).netloc
    body = clean(" ".join(doc.main), 4801) or clean(" ".join(doc.body), 4801) or "No readable text on this page."
    if len(body) > 4800:
        body = body[:4780] + " ... [truncated]"
    return "|".join([title, body, *doc.links])


if __name__ == "__main__":
    # Defense in depth only. This Python hook is not an OS sandbox.
    def deny(event, args):
        if event == "open" or event.startswith(("socket.", "subprocess.", "os.", "ctypes.")):
            raise PermissionError("denied")
    sys.addaudithook(deny)
    try:
        url = sys.stdin.buffer.readline(98).strip().decode("ascii")
        body = sys.stdin.buffer.read(524289)
        if len(body) > 524288:
            raise ValueError("oversize")
        sys.stdout.buffer.write(extract(url, sys.argv[1], body).encode("ascii"))
    except Exception:
        sys.exit(1)
