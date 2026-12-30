//! No remote markup, scripts, styles or escape codes enter the compositor.
use super::*;
use zeroize::Zeroize;

pub const NATIVE: &str = "Native Cloudflare";
pub const GOOGLE: &str = "Native Google";
pub fn native(resolver: &str) -> bool {
    matches!(resolver, NATIVE | GOOGLE)
}

pub const LAB: &str = "VirtualBox lab";
pub const LAB_URL: &str = "aether://lab";

fn lab_document(frame: &str) -> Option<(&str, &str)> {
    let payload = reader_payload(frame.strip_prefix("GX-LAB/1 ")?)?;
    let (title, body) = payload.split_once('|')?;
    if title.is_empty()
        || title.len() > 64
        || body.is_empty()
        || body.len() > 4800
        || body.contains('|')
    {
        return None;
    }
    Some((title, body))
}

/// Validate framing before any response reaches a tab.
pub fn reader_payload(data: &str) -> Option<&str> {
    let (size, text) = data.split_once(' ')?;
    if size.starts_with('0')
        || !size.bytes().all(|b| b.is_ascii_digit())
        || !(1..=5800).contains(&text.len())
        || size.parse::<usize>().ok()? != text.len()
        || !text.bytes().all(|b| (32..=126).contains(&b))
    {
        return None;
    }
    Some(text)
}

#[test]
fn response_length_is_exact() {
    assert_eq!(reader_payload("3 a b"), Some("a b"));
    for input in [
        "3 ab", "3 abcd", "0 ", "1 ", "01 x", "+1 x", "1 \n", "1 x\0", "x", "1 \u{e9}",
    ] {
        assert_eq!(reader_payload(input), None);
    }
    assert!(reader_payload(&format!("5800 {}", "x".repeat(5800))).is_some());
    assert!(reader_payload(&format!("5801 {}", "x".repeat(5801))).is_none());
}

#[derive(Default)]
pub(super) struct Page {
    pub url: String,
    pub serial: Option<u32>,
    pub tls: String,
    pub title: String,
    pub text: String,
    pub links: Vec<String>,
    offset: usize,
    max: core::cell::Cell<usize>,
    layout: core::cell::RefCell<Layout>,
}

#[derive(Default)]
struct Layout {
    width: Option<i32>,
    lines: Vec<(u16, u16)>,
}

pub fn candidate(url: &str) -> bool {
    url.len() <= 96
        && url.starts_with("https://")
        && url.len() > 8
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/._~-".contains(&b))
}

impl Layout {
    // Page::receive replaces the entire page, including this cache.
    fn wrap(&mut self, text: &str, w: i32) {
        if self.width == Some(w) {
            return;
        }
        self.width = Some(w);
        self.lines.clear();
        // Input has already been checked for printable ASCII. Wrap at spaces,
        // splitting only tokens that cannot fit even on an empty line.
        let mut rest = text.trim_start();
        while !rest.is_empty() {
            let mut width = 0;
            let mut end = rest.len();
            let mut space = None;
            for (i, b) in rest.bytes().enumerate() {
                if b == b' ' {
                    space = Some(i)
                }
                width += advance(BODY, b);
                if width > w {
                    end = space.unwrap_or(i).max(1);
                    break;
                }
            }
            // The validated document body is at most 4800 ASCII bytes.
            let start = text.len() - rest.len();
            self.lines.push((start as u16, (start + end) as u16));
            rest = rest[end..].trim_start();
        }
    }
}

#[test]
fn wrapping_respects_width_and_replacement() {
    let mut page = Page::parse("TLSv1.3|Title| abc def ").unwrap();
    page.layout.get_mut().wrap(&page.text, 1);
    assert_eq!(page.layout.get_mut().lines.len(), 6);
    page.layout.get_mut().wrap(&page.text, 1000);
    assert_eq!(page.layout.get_mut().lines, [(1, 9)]);
    page.receive("TLSv1.3|A|x");
    page.layout.get_mut().wrap(&page.text, 1000);
    assert_eq!(page.layout.get_mut().lines, [(0, 1)]);
}

#[test]
fn wipe_removes_page_buffers_and_request_id() {
    let mut p = Page::begin("https://example.com/path".into());
    p.receive("TLSv1.3|title|body|https://example.com/linked");
    assert_eq!(p.links.len(), 1);
    p.serial = Some(9);
    p.wipe();
    assert!(p.url.is_empty() && p.title.is_empty() && p.text.is_empty());
    assert!(p.tls.is_empty() && p.links.is_empty() && p.serial.is_none());
}

impl Drop for Page {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl Page {
    fn wipe(&mut self) {
        self.url.zeroize();
        self.title.zeroize();
        self.text.zeroize();
        self.links.zeroize();
        self.tls.zeroize();
        self.serial = None;
        self.layout.get_mut().lines.clear();
    }

    pub(super) fn new(url: String, title: String, text: String) -> Self {
        Self {
            url,
            title,
            text,
            serial: None,
            tls: String::new(),
            links: Vec::new(),
            offset: 0,
            max: Default::default(),
            layout: Default::default(),
        }
    }
    pub fn begin(url: String) -> Self {
        let title = if url == LAB_URL {
            "Waiting for the second Aether guest..."
        } else {
            "Loading via HTTPS..."
        }
        .into();
        let mut page = Self::new(url, title, String::new());
        page.serial = Some(0);
        page
    }
    fn parse(data: &str) -> Option<Self> {
        if data.len() > 5800 || !data.bytes().all(|b| (32..=126).contains(&b)) {
            return None;
        }
        let mut parts = data.split('|');
        let tls = parts.next()?;
        if !matches!(tls, "TLSv1.2" | "TLSv1.3") {
            return None;
        }
        let title = parts.next()?;
        let text = parts.next()?;
        if title.is_empty() || title.len() > 64 || text.is_empty() || text.len() > 4800 {
            return None;
        }
        let mut page = Self::new(String::new(), title.into(), text.into());
        page.tls = tls.into();
        for link in parts {
            if page.links.len() >= 6 || !candidate(link) {
                return None;
            }
            page.links.push(link.into())
        }
        Some(page)
    }
    pub fn receive(&mut self, data: &str) {
        if self.url == LAB_URL {
            let (title,text)=lab_document(data).unwrap_or(("Lab page unavailable","The peer did not provide a complete text document. No public connection was attempted."));
            *self = Self::new(LAB_URL.into(), title.into(), text.into());
            return;
        }
        let url = core::mem::take(&mut self.url);
        *self=Self::parse(data).unwrap_or_else(||{
            let (title,text)=if data=="VIDEO_UNAVAILABLE" && matches!(url.as_str(),"https://www.youtube.com"|"https://www.youtube.com/"){
                ("YouTube needs video support","This page could not load in the text reader. For playback, open YouTube-on-Windows.cmd from the Aether folder. That opens Edge outside Aether. No Windows browser has been started.")
            }else{
                ("Page unavailable","Check the address, TLS certificate and connection. Redirects, downloads, private addresses and unsupported sites are blocked. Ctrl + L to retry.")
            };
            Self::new(String::new(),title.into(),text.into())
        });
        self.url = url;
    }
    pub fn scroll(&mut self, down: bool) {
        self.offset = if down {
            (self.offset + 3).min(self.max.get())
        } else {
            self.offset.saturating_sub(3)
        };
    }
    pub fn row(&self, r: Rect, i: usize) -> Rect {
        rect(
            r.x + 188,
            r.y + r.h - 39 - 23 * (self.links.len() - i) as i32,
            r.w - 210,
            22,
        )
    }
    pub fn draw(&self, c: &mut Canvas, r: Rect, details: bool, resolver: &str) {
        let x = r.x + 190;
        let y = r.y + 114;
        let w = r.w - 212;
        let clip = c.clip;
        c.clip = clip.intersect(rect(x, y - 5, w, r.h - 110));
        let demo = self.url == "aether://dom";
        let script = demo || self.url == "aether://js";
        let host = if demo {
            "DOM playground"
        } else if script {
            "JavaScript"
        } else if resolver == LAB {
            "Aether network lab"
        } else {
            self.url[8..].split('/').next().unwrap_or("")
        };
        c.text(x, y, host, HEAD, MINT);
        let status = if self.serial.is_some() {
            "Pending"
        } else if self.tls.is_empty() {
            "Unavailable"
        } else {
            &self.tls
        };
        c.text(
            x,
            y + 29,
            &if script {
                String::from("Local execution    /    Isolated process")
            } else if resolver == LAB {
                String::from("Private switch    /    Native TCP    /    Unencrypted test data")
            } else if native(resolver) {
                if details {
                    format!("{status}    /    Aether TCP    /    {resolver} DoH")
                } else if self.serial.is_some() {
                    String::from("Connecting...")
                } else if self.tls.is_empty() {
                    String::from("Connection unavailable")
                } else {
                    String::from("HTTPS    /    Restricted web view")
                }
            } else {
                format!("{status}    /    {resolver} DNS    /    Text only")
            },
            BOLD,
            DIM,
        );
        if details {
            let lines = if demo {
                [
                    "Local HTML document    /    No HTTPS request",
                    "The script reads a quantity using getElementById.",
                    "It updates an output element using querySelector.",
                    "Ctrl + L    dom 9    Enter to change the quantity",
                    "Ctrl + I to return",
                ]
            } else if script {
                [
                    "Micro QuickJS    /    One fresh context per command",
                    "Ctrl + L    js 6*7    Enter",
                    "No access to pages, files or networking",
                    "Printable ASCII results up to 192 bytes",
                    "Ctrl + I to return",
                ]
            } else if resolver == LAB {
                [
                    "VirtualBox internal switch",
                    "Aether guest to Aether guest",
                    "Only the fixed lab request is sent.",
                    "No public route, DNS or TLS in this test.",
                    "Ctrl + I to return",
                ]
            } else if native(resolver) {
                [
                    "Aether PCnet and IPv4 TCP",
                    if resolver == GOOGLE {
                        "DNS over HTTPS via Google"
                    } else {
                        "DNS over HTTPS via Cloudflare"
                    },
                    "TLS 1.3 with certificate and hostname checks",
                    "16 KiB limit. One restricted script on compatible pages.",
                    "Ctrl + I to return",
                ]
            } else {
                [
                    "HTTPS GET via Windows helper",
                    "No forms, scripts, images or cookies",
                    "Links require Enter before navigation",
                    "The site can see the host IP address.",
                    "Ctrl + I to return",
                ]
            };
            for (i, s) in lines.iter().enumerate() {
                c.text(x, y + 65 + i as i32 * 23, s, BOLD, TEXT);
            }
            c.clip = clip;
            return;
        }
        c.text(x, y + 58, &self.title, HEAD, TEXT);
        let first = y + 92;
        let bottom = self.row(r, 0).y - 6;
        let rows = ((bottom - first) / 23).max(1) as usize;
        let body = rect(x, first, w, bottom - first);
        c.clip = clip.intersect(body);
        let mut layout = self.layout.borrow_mut();
        layout.wrap(&self.text, w);
        self.max.set(layout.lines.len().saturating_sub(rows));
        for (i, &(start, end)) in layout.lines.iter().skip(self.offset).take(rows).enumerate() {
            c.text(
                x,
                first + i as i32 * 23,
                &self.text[start as usize..end as usize],
                BODY,
                TEXT,
            );
        }
        for (i, url) in self.links.iter().enumerate() {
            let b = self.row(r, i);
            c.clip = clip.intersect(b);
            let start = c.text(x, b.y, &format!("{}   ", i + 1), BOLD, BLUE);
            c.text(start, b.y, url, BOLD, BLUE);
        }
        c.clip = clip.intersect(rect(x, r.y + r.h - 34, w, 30));
        c.text(
            x,
            r.y + r.h - 29,
            &if demo {
                String::from("Ctrl + L    dom 1 to dom 9    /    Ctrl + I    How it works")
            } else if script {
                String::from("Ctrl + L    js 6*7    Enter     /     Ctrl + I    Details")
            } else if resolver == LAB {
                String::from(
                    "Ctrl + L    lab    Enter to request again     /     Ctrl + I    Inspect",
                )
            } else {
                format!(
                    "PgUp / PgDn   {} of {}     Links   1-6 then Enter",
                    self.offset + 1,
                    self.max.get() + 1
                )
            },
            SMALL,
            DIM,
        );
        c.clip = clip
    }
}

#[test]
fn untrusted_response_bounds() {
    for input in [
        "",
        "DENIED",
        "TLSv1.1|x|y",
        "TLSv1.3|x|y|file:///a",
        "TLSv1.3|a|line\n",
        "TLSv1.3|a|\x1b",
        "TLSv1.3|x|y|http://insecure",
    ] {
        assert!(Page::parse(input).is_none())
    }
    assert!(Page::parse("TLSv1.3|Hello|Text|https://example.com").is_some());
    let mut data = String::from("TLSv1.2|Title|");
    let mut seed = 7u32;
    for _ in 0..8000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        data.push((seed >> 24) as u8 as char);
        let _ = Page::parse(&data);
    }
    assert!(Page::parse(&data).is_none())
}

#[test]
fn lab_rejects_mixed_protocols_and_malformed_frames() {
    for frame in [
        "GX-LAB/1 4 A|B",
        "GX-LAB/1 3 A|Bextra",
        "GX-LAB/1 3 A|\n",
        "GX-LAB/1 3 A||",
        "GX-LAB/1 2 |B",
        "TLSv1.3|Hello|Body",
    ] {
        assert!(lab_document(frame).is_none());
    }
    let mut seed = 777u32;
    let mut fuzz = String::new();
    for _ in 0..512 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        fuzz.push((seed >> 24) as u8 as char);
        let _ = lab_document(&format!("GX-LAB/1 {} {fuzz}", fuzz.len()));
    }
}
