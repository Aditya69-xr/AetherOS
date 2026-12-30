//! Offline guides, native HTTPS and the separate legacy helper profile.
use super::*;
use zeroize::Zeroizing;

// Reserve the complete input limit before typing, avoiding abandoned prefixes
// when the allocator would otherwise grow an address buffer.
fn address(text: &str) -> Zeroizing<String> {
    let mut input = Zeroizing::new(String::with_capacity(96));
    input.push_str(text);
    input
}

const PAGES: [(&str, &str, [&str; 3]); 5] = [
    (
        "aether://home",
        "Welcome to Gxsink",
        [
            "Explore the offline Aether guides.",
            "Choose a page on the left or press Ctrl + L to enter its address.",
            "Use the native internet image for HTTPS text browsing.",
        ],
    ),
    (
        "aether://terminal",
        "Terminal",
        [
            "Press Alt + T for Terminal or Alt + N for Notes.",
            "Use echo hello > /tmp/demo then cat /tmp/demo.",
            "Ctrl + Shift + D splits the terminal. Tab completes commands.",
        ],
    ),
    (
        "aether://privacy",
        "Session privacy",
        [
            "External navigation and device access are unavailable.",
            "Close Gxsink to discard the current page and navigation list.",
            "Alt + P opens session controls on the desktop.",
        ],
    ),
    (
        "aether://kernel",
        "Process isolation",
        [
            "The boot check runs seven ring 3 tasks on one virtual CPU.",
            "It checks page faults, yield, exit and a CPU time budget.",
            "Desktop apps still run inside the kernel. Keep data non-sensitive.",
        ],
    ),
    (
        "aether://keys",
        "Desktop shortcuts",
        [
            "Alt + 1, 2 or 3 selects a workspace. Alt + Tab switches windows.",
            "Alt + T opens Terminal. Alt + N opens Notes. Alt + L tiles windows.",
            "Release input with Right Ctrl in VirtualBox or Ctrl + Alt + G in QEMU.",
        ],
    ),
];

pub(super) fn button(w: i32) -> Rect {
    rect((w - 435 + 400) / 2 - 55, 7, 110, 36)
}
const NATIVE_SITES: [(&str, &str); 4] = [
    ("Example", "https://example.com"),
    (
        "YouTube sample",
        "https://www.youtube.com/embed/jNQXAC9IVRw",
    ),
    ("Example.org", "https://example.org"),
    ("Example.net", "https://example.net"),
];
const SITES: [(&str, &str); 4] = [
    ("Python", "https://www.python.org"),
    ("Rust", "https://doc.rust-lang.org/book/"),
    ("Example", "https://example.com"),
    ("YouTube", "https://www.youtube.com"),
];
fn shortcut(r: Rect, i: usize) -> Rect {
    let step = (r.w - 216) / 2;
    rect(
        r.x + 191 + (i % 2) as i32 * step,
        r.y + r.h - 233 + (i / 2) as i32 * 55,
        step - 10,
        46,
    )
}
pub(super) fn window(w: i32, h: i32) -> Rect {
    let width = (w - 50).min(1040);
    let height = (h - 74).min(624);
    rect((w - width) / 2, TOP + (h - TOP - height) / 2, width, height)
}
fn nav(r: Rect, i: usize) -> Rect {
    rect(r.x + 12 + i as i32 * 42, r.y + 49, 38, 34)
}
fn addr(r: Rect) -> Rect {
    rect(r.x + 144, r.y + 49, r.w - 162, 34)
}
fn link(r: Rect, i: usize) -> Rect {
    rect(r.x + 14, r.y + 106 + i as i32 * 38, 143, 35)
}
fn close(r: Rect) -> Rect {
    rect(r.x + r.w - 48, r.y + 3, 40, 36)
}
fn inspect(r: Rect) -> Rect {
    rect(r.x + r.w - 176, r.y + 4, 120, 34)
}
#[derive(Default)]
pub(super) struct Browser {
    pub resolver: Option<&'static str>,
    pub remote: Option<reader::Page>,
    pub previous: Option<reader::Page>,
    next: Option<reader::Page>,
    page: usize,
    back: Vec<usize>,
    forward: Vec<usize>,
    edit: Option<Zeroizing<String>>,
    blocked: bool,
    details: bool,
}
pub(super) fn local(address: &str) -> Option<usize> {
    PAGES.iter().position(|p| p.0 == address)
}
// Convert only explicit, complete video IDs. Never forward a query string,
// tracking suffix, credentials or an arbitrary destination to the helper.
fn video_id(address: &str) -> Option<&str> {
    let id = [
        "yt ",
        "https://www.youtube.com/watch?v=",
        "https://youtube.com/watch?v=",
        "https://youtu.be/",
    ]
    .iter()
    .find_map(|prefix| address.strip_prefix(prefix))?;
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    .then_some(id)
}

impl Browser {
    pub fn can_switch_dns(&self) -> bool {
        self.page == 0 && self.remote.is_none() && self.edit.is_none()
    }

    fn sites(&self) -> &'static [(&'static str, &'static str)] {
        if self.resolver.is_some_and(reader::native) {
            &NATIVE_SITES
        } else {
            &SITES
        }
    }

    pub fn new(resolver: Option<&'static str>) -> Self {
        Self {
            resolver,
            ..Self::default()
        }
    }
    fn leave_page(&mut self) {
        self.remote = None;
        self.previous = None;
        self.next = None;
        self.reset_bar();
    }
    pub(super) fn script_pending(&self) -> bool {
        self.resolver.is_some_and(reader::native)
            && self.edit.as_ref().is_some_and(|s| {
                s.starts_with("js ") || s.as_str() == "dom" || s.starts_with("dom ")
            })
    }
    pub(super) fn run_script(&mut self, worker: impl FnOnce(Job<'_>) -> Option<u64>) {
        let source = self.edit.take().unwrap();
        let mut reply = Zeroizing::new([0u8; 192]);
        let demo = !source.starts_with("js ");
        let mut record = *b":dom6";
        let command = match source.as_bytes() {
            b"dom" => ":dom6",
            [b'd', b'o', b'm', b' ', n @ b'1'..=b'9'] => {
                record[4] = *n;
                core::str::from_utf8(&record).unwrap_or_default()
            }
            _ if demo => "",
            _ => &source[3..],
        };
        let output = worker(Job::Script(command, &mut reply))
            .and_then(|n| reply.get(..usize::try_from(n).ok()?))
            .filter(|s| s.iter().all(|b| (32..=126).contains(b)))
            .and_then(|s| core::str::from_utf8(s).ok());
        let rendered;
        let text = match output {
            Some(value) if demo => {
                let pair = value.strip_prefix("Total ").and_then(|s| s.split_once(' '));
                if let Some((qty, sum)) = pair.filter(|(q, s)| {
                    q.as_bytes() == &record[4..]
                        && (1..=2).contains(&s.len())
                        && s.bytes().all(|c| c.is_ascii_digit())
                }) {
                    rendered = format!("{qty} x 7 = {sum}");
                    &rendered
                } else {
                    "Unexpected document result."
                }
            }
            Some("") => "(empty string)",
            Some(value) => value,
            None if demo => "Enter dom followed by a number from 1 to 9.",
            None => "Evaluation stopped. Check syntax, time and output limits.",
        };
        self.next = None;
        self.previous = self.remote.take().filter(|p| p.serial.is_none());
        self.remote = Some(reader::Page::new(
            if demo { "aether://dom" } else { "aether://js" }.into(),
            if demo {
                "Updated by JavaScript"
            } else {
                "JavaScript result"
            }
            .into(),
            text.into(),
        ));
        self.reset_bar();
    }
    fn reset_bar(&mut self) {
        self.edit = None;
        self.blocked = false;
        self.details = false
    }
    fn visit(&mut self, id: usize) {
        self.leave_page();
        if id != self.page {
            if self.back.len() == 16 {
                self.back.remove(0);
            }
            self.back.push(self.page);
            self.forward.clear();
            self.page = id;
        }
    }
    fn action(&mut self, i: usize) {
        self.reset_bar();
        if i == 0 && self.remote.is_some() {
            self.next = self.remote.take().filter(|p| p.serial.is_none());
            self.remote = self.previous.take();
            return;
        }
        if i == 1 {
            if self.next.is_some() {
                self.previous = self.remote.take();
                self.remote = self.next.take();
                return;
            }
            if self.remote.is_some() {
                return;
            }
        }
        self.leave_page();
        match i {
            0 => {
                if let Some(id) = self.back.pop() {
                    self.forward.push(self.page);
                    self.page = id
                }
            }
            1 => {
                if let Some(id) = self.forward.pop() {
                    self.back.push(self.page);
                    self.page = id
                }
            }
            _ => self.visit(0),
        }
    }
    pub fn damage(&self, w: i32, h: i32, k: Key) -> Rect {
        let r = window(w, h);
        let page = self.remote.is_some() && !self.details && !self.blocked;
        if page && self.edit.is_none() && matches!(k, Key::PgDown | Key::PgUp | Key::Down | Key::Up)
        {
            // Only the wrapped text and position indicator can change.
            rect(r.x + 190, r.y + 206, r.w - 212, r.h - 216)
        } else if (self.edit.is_some() && matches!(k, Key::Text(_) | Key::Back))
            || (page && matches!(k, Key::Ctrl(b'l') | Key::Text(b'1'..=b'6')))
            || (page && self.edit.is_some() && k == Key::Esc)
        {
            addr(r)
        } else {
            r.inset(-19)
        }
    }
    pub fn key(&mut self, k: Key) -> bool {
        self.key_with_router(k, local)
    }
    pub fn key_with_router(&mut self, k: Key, route: impl FnOnce(&str) -> Option<usize>) -> bool {
        use Key::*;
        if let Some(p) = self.remote.as_mut() {
            if self.edit.is_none() && !self.details && !self.blocked {
                match k {
                    PgUp | Up | PgDown | Down => {
                        p.scroll(matches!(k, PgDown | Down));
                        return true;
                    }
                    Text(n @ b'1'..=b'6') => {
                        self.edit = p.links.get((n - b'1') as usize).map(|s| address(s));
                        return true;
                    }
                    _ => (),
                }
            }
        }
        match k {
            Close | Alt(b'w') => return false,
            Esc if self.edit.is_some() || self.blocked || self.details => self.reset_bar(),
            Esc if self.remote.is_some() => self.leave_page(),
            Esc => return false,
            Ctrl(b'l') => {
                self.reset_bar();
                self.edit = Some(address(""))
            }
            Ctrl(b'i') => {
                self.edit = None;
                self.blocked = false;
                self.details = !self.details
            }
            Alt(b'b') => self.action(0),
            Alt(b'f') => self.action(1),
            Home => self.visit(0),
            Enter => {
                if let Some(mut s) = self.edit.take() {
                    if self.resolver == Some(LAB) && s.as_str() == "lab" {
                        s = address(LAB_URL);
                    }
                    if self.resolver.is_some() && self.resolver != Some(LAB) {
                        if let Some((_, url)) = self
                            .sites()
                            .iter()
                            .find(|(name, _)| name.eq_ignore_ascii_case(&s))
                        {
                            s = address(url)
                        }
                    }
                    if self.resolver.is_some()
                        && s.contains('.')
                        && !s.contains(':')
                        && s.len() <= 88
                    {
                        s.insert_str(0, "https://")
                    }
                    if self.resolver.is_some() && self.resolver != Some(LAB) {
                        if let Some(video) = video_id(&s) {
                            let mut target = address("https://www.youtube.com/embed/");
                            target.push_str(video);
                            s = target;
                        }
                    }
                    if self.resolver.is_some_and(reader::native)
                        && s.eq_ignore_ascii_case("youtube")
                    {
                        s = address(NATIVE_SITES[1].1);
                    }
                    let id = route(&s);
                    if let Some(i) = id.filter(|&i| PAGES.get(i).is_some_and(|p| p.0 == s.as_str()))
                    {
                        self.visit(i)
                    } else if match self.resolver {
                        Some(LAB) => id == Some(6) && s.as_str() == LAB_URL,
                        Some(_) => id == Some(5) && reader::candidate(&s),
                        None => false,
                    } {
                        self.next = None;
                        self.previous = self.remote.take().filter(|p| p.serial.is_none());
                        self.remote = Some(reader::Page::begin(core::mem::take(&mut *s)));
                        self.reset_bar();
                    } else {
                        self.leave_page();
                        self.blocked = true
                    }
                }
            }
            Back => {
                if let Some(s) = self.edit.as_mut() {
                    s.pop();
                } else {
                    self.action(0)
                }
            }
            Text(b) => {
                if let Some(s) = self.edit.as_mut() {
                    if s.len() < 96 && (32..=126).contains(&b) {
                        s.push(b as char)
                    }
                } else if (b'1'..=b'5').contains(&b) {
                    self.visit((b - b'1') as usize)
                }
            }
            _ => (),
        }
        true
    }
    pub fn click(&mut self, w: i32, h: i32, x: i32, y: i32) -> bool {
        let r = window(w, h);
        if self.shortcuts(r) {
            for (i, (_, url)) in self.sites().iter().enumerate() {
                if shortcut(r, i).contains(x, y) {
                    self.edit = Some(address(url));
                    return true;
                }
            }
        }
        if close(r).contains(x, y) {
            return false;
        }
        if addr(r).contains(x, y) {
            return self.key(Key::Ctrl(b'l'));
        }
        if inspect(r).contains(x, y) {
            return self.key(Key::Ctrl(b'i'));
        }
        if let Some(p) = &self.remote {
            if !self.details {
                for (i, link) in p.links.iter().enumerate() {
                    if p.row(r, i).contains(x, y) {
                        self.edit = Some(address(link));
                        return true;
                    }
                }
            }
        }
        for i in 0..3 {
            if nav(r, i).contains(x, y) {
                self.action(i)
            }
        }
        for i in 0..PAGES.len() {
            if link(r, i).contains(x, y) {
                self.visit(i)
            }
        }
        true
    }
    fn shortcuts(&self, r: Rect) -> bool {
        self.resolver.is_some()
            && self.resolver != Some(LAB)
            && self.page == 0
            && self.remote.is_none()
            && !self.details
            && !self.blocked
            && r.h >= 490
            && r.w >= 775
    }
    pub fn draw(&self, c: &mut Canvas, tabs: usize) {
        let r = window(c.w, c.h);
        c.shadow(r);
        c.round(r, 15, EDGE);
        c.round(r.inset(1), 14, BAR);
        c.dot(r.x + 25, r.y + 21, 9, MINT);
        c.dot(r.x + 25, r.y + 21, 5, BAR);
        c.text(r.x + 44, r.y + 10, "Gxsink", HEAD, TEXT);
        c.text(
            r.x + 135,
            r.y + 13,
            if self.resolver == Some(LAB) {
                "NATIVE TCP    /    LAB"
            } else if self.resolver.is_some_and(reader::native) {
                "TEXT BROWSER    /    PREVIEW"
            } else if self.resolver.is_some() {
                "HTTPS    /    TEXT READER"
            } else {
                "OFFLINE     /     BUILT-IN PAGES"
            },
            SMALL,
            MINT,
        );
        c.center(
            inspect(r),
            if self.details {
                "Close inspector"
            } else {
                "Inspect   Ctrl+I"
            },
            BOLD,
            BLUE,
        );
        if self.resolver.is_some() && r.w >= 780 {
            c.text(
                r.x + 338,
                r.y + 12,
                &format!("{tabs} / 4 tabs     Ctrl+T   New     Ctrl+Tab   Next     Ctrl+W   Close"),
                SMALL,
                DIM,
            );
        }
        c.center(close(r), "x", HEAD, TEXT);
        for (i, label) in ["<", ">", "~"].iter().enumerate() {
            c.round(nav(r, i), 8, PANEL);
            c.center(nav(r, i), label, MONO, DIM)
        }
        let bar = addr(r);
        c.round(bar, 9, if self.edit.is_some() { MINT } else { EDGE });
        c.round(bar.inset(1), 8, PANEL);
        let (url, title, lines) = &PAGES[self.page];
        let shown = if let Some(s) = &self.edit {
            let cols = (bar.w - 112) as usize / advance(COMPACT, b' ') as usize;
            &s[s.len().saturating_sub(cols)..]
        } else {
            self.remote.as_ref().map_or(*url, |p| p.url.as_str())
        };
        let clip = c.clip;
        c.clip = clip.intersect(rect(bar.x + 10, bar.y, bar.w - 96, bar.h));
        let end = c.text(bar.x + 14, bar.y + 8, shown, COMPACT, TEXT);
        if self.edit.is_some() {
            c.text(end, bar.y + 8, "|", COMPACT, TEXT);
        }
        c.clip = clip;
        if self.edit.is_none() {
            c.text(bar.x + bar.w - 69, bar.y + 8, "Ctrl + L", BOLD, DIM);
        }
        // Address edits never require rewrapping the current document.
        if clip.intersect(bar) == clip {
            return;
        }
        c.fill(rect(r.x + 1, r.y + 94, r.w - 2, 1), EDGE);
        c.fill(rect(r.x + 168, r.y + 95, 1, r.h - 96), EDGE);
        for (i, label) in ["Start", "Terminal", "Privacy", "About", "Shortcuts"]
            .iter()
            .enumerate()
        {
            let b = link(r, i);
            let chosen = self.remote.is_none() && self.page == i;
            if chosen {
                c.round(b, 8, 0x263646)
            }
            c.text(
                b.x + 10,
                b.y + 9,
                &format!("{}    {label}", i + 1),
                BOLD,
                if chosen { MINT } else { DIM },
            );
        }
        if let (Some(page), Some(resolver)) = (&self.remote, self.resolver) {
            page.draw(c, r, self.details, resolver);
            return;
        }
        let x = r.x + 191;
        let mut y = r.y + 117;
        let (title, body) = if self.blocked {
            (
                "Navigation blocked",
                [
                    if self.resolver == Some(LAB) {
                        "Only the lab peer and local guides are available."
                    } else if self.resolver.is_some() {
                        "Use an HTTPS address without a query, port or login."
                    } else {
                        "Only the five local addresses in this window are available."
                    },
                    "No DNS request or download was made.",
                    "Press Esc to return to the current page.",
                ],
            )
        } else if self.details {
            (
                "Page inspector",
                [
                    "Source     Embedded text document",
                    if self.resolver == Some(LAB) {
                        "Network    VirtualBox internal switch only"
                    } else if self.resolver.is_some_and(reader::native) {
                        if self.resolver == Some(reader::GOOGLE) {
                            "Google encrypted DNS    /    Ctrl + D to switch on Start"
                        } else {
                            "Cloudflare encrypted DNS    /    Ctrl + D to switch on Start"
                        }
                    } else if self.resolver.is_some() {
                        "Network    Windows HTTPS helper enabled"
                    } else {
                        "Network    No network interface in normal launches"
                    },
                    if self.resolver.is_some_and(reader::native) {
                        "Restricted page scripts. No file, network or clipboard APIs."
                    } else {
                        "Access     No scripts, storage API, clipboard or device bridge"
                    },
                ],
            )
        } else if let Some(provider) = self.resolver {
            match self.page {
                0 if reader::native(provider) => (
                    "Browse with Gxsink",
                    [
                        "Ctrl + L    Enter a public HTTPS address or yt VIDEO_ID.",
                        "Type dom 6 to test page scripts. Ctrl + M plays local video.",
                        "Experimental HTTPS. Avoid passwords and sensitive data.",
                    ],
                ),
                3 if reader::native(provider) => (
                    "About Gxsink",
                    [
                        "Aether loads public text pages without a host browser.",
                        "Press Ctrl + I for connection details. Ctrl + D changes DNS on Start.",
                        "Use only public test information. Alt + T or Alt + N switches apps.",
                    ],
                ),
                2 if reader::native(provider) => (
                    "Native network privacy",
                    [
                        "Aether handles TCP, encrypted DNS and TLS inside this guest.",
                        "The resolver sees domain names. Sites can see your public IP.",
                        "A matching CSP can enable one isolated script. No cookies.",
                    ],
                ),
                0 | 2 if provider == LAB => (
                    "Aether network lab",
                    [
                        "Press Ctrl + L, type lab and press Enter.",
                        "Gxsink requests one text document from another Aether guest.",
                        "Private switch only. No internet or encrypted transport.",
                    ],
                ),
                0 => (
                    "Read the web",
                    [
                        "Ctrl + L    Enter an HTTPS address or yt VIDEO_ID for a YouTube title.",
                        "Only public text pages load. No scripts, sign-ins or cookies.",
                        if provider == "Google" {
                            "Encrypted DNS via Google. Sites see your IP address."
                        } else {
                            "Encrypted DNS via Cloudflare. Sites see your IP address."
                        },
                    ],
                ),
                2 => (
                    "Reader privacy",
                    [
                        "Each request goes through the Windows HTTPS helper.",
                        "The DNS provider sees the domain. Websites see your IP.",
                        "No automatic redirects or subrequests. Close to clear pages.",
                    ],
                ),
                _ => (*title, *lines),
            }
        } else {
            (*title, *lines)
        };
        c.text(x, y, title, TITLE, if self.blocked { GOLD } else { TEXT });
        y += 45;
        for line in body {
            let mut row = String::new();
            for word in line.split_ascii_whitespace() {
                if width(BOLD, &row) + width(BOLD, word) + 6 > r.w - 216 {
                    c.text(x, y, &row, BOLD, DIM);
                    y += 19;
                    row.clear()
                }
                if !row.is_empty() {
                    row.push(' ')
                }
                row.push_str(word)
            }
            c.text(x, y, &row, BOLD, DIM);
            y += 30
        }
        if self.shortcuts(r) {
            for (i, (name, _)) in self.sites().iter().enumerate() {
                let b = shortcut(r, i);
                c.round(b, 6, PANEL);
                c.text(b.x + 16, b.y + 12, name, BOLD, TEXT);
                let label = if *name == "YouTube" {
                    "No video"
                } else {
                    "Preview  >"
                };
                c.text(b.x + b.w - 88, b.y + 13, label, SMALL, DIM);
            }
        }
        if r.h > 430 {
            let card = rect(x, r.y + r.h - 112, r.w - 218, 78);
            c.round(card, 12, PANEL);
            c.text(x + 17, card.y + 14, "Session only", HEAD, MINT);
            c.text(
                x + 17,
                card.y + 43,
                if self.resolver.is_some() {
                    "Enter to open. Text only. Alt + W clears tabs."
                } else {
                    "Close to clear navigation. No web engine loaded."
                },
                BOLD,
                DIM,
            );
        }
    }
}

#[test]
fn navigation_is_exact_bounded_and_local() {
    let mut b = Browser::default();
    for i in 0..64 {
        b.visit(i % 5)
    }
    assert_eq!(b.back.len(), 16);
    for s in [
        "https://example.invalid",
        "file:///notes",
        "aether://home?x",
        "aether://home/..",
        "javascript:1",
        "aether://home@other",
        "",
    ] {
        b.edit = Some(address(s));
        b.key(Key::Enter);
        assert!(b.blocked && b.edit.is_none() && b.page == 3);
    }
    b.edit = Some(address("aether://keys"));
    b.key(Key::Enter);
    assert_eq!(b.page, 4);
    b.action(0);
    assert_eq!(b.page, 3);
    b.action(1);
    assert_eq!(b.page, 4);
    b.key(Key::Ctrl(b'l'));
    for _ in 0..512 {
        b.key(Key::Text(b'x'));
    }
    assert_eq!(b.edit.unwrap().len(), 96);
}
