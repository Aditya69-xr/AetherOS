//! Offline browser chrome. Only built-in pages can be resolved. No HTML,
//! external URLs, file bridge, script engine, downloads or network calls.
use super::*;

const PAGES: [(&str, &str, [&str; 3]); 5] = [
    (
        "aether://home",
        "Welcome to Gxsink",
        [
            "Explore the offline Aether guides.",
            "Choose a page on the left or press Ctrl + L to enter its address.",
            "Web browsing is unavailable in this build.",
        ],
    ),
    (
        "aether://terminal",
        "Terminal",
        [
            "Try ls or dir, then cat Build.txt to read a note.",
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
            "Ctrl + Alt + G releases keyboard and mouse to Windows.",
        ],
    ),
];

pub(super) fn button(w: i32) -> Rect {
    rect((w - 435 + 400) / 2 - 55, 7, 110, 36)
}
fn window(w: i32, h: i32) -> Rect {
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
    page: usize,
    back: Vec<usize>,
    forward: Vec<usize>,
    edit: Option<String>,
    blocked: bool,
    details: bool,
}
pub(super) fn local(address: &str) -> Option<usize> {
    PAGES.iter().position(|p| p.0 == address)
}
impl Browser {
    fn reset_bar(&mut self) {
        self.edit = None;
        self.blocked = false;
        self.details = false
    }
    fn visit(&mut self, id: usize) {
        self.reset_bar();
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
        if self.edit.is_some() && matches!(k, Key::Text(_) | Key::Back) {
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
        match k {
            Close | Alt(b'w') => return false,
            Esc if self.edit.is_some() || self.blocked || self.details => self.reset_bar(),
            Esc => return false,
            Ctrl(b'l') => {
                self.reset_bar();
                self.edit = Some(String::new())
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
                if let Some(s) = self.edit.take() {
                    if let Some(id) = route(&s).filter(|&i| PAGES.get(i).is_some_and(|p| p.0 == s))
                    {
                        self.visit(id)
                    } else {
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
        if close(r).contains(x, y) {
            return false;
        }
        if addr(r).contains(x, y) {
            return self.key(Key::Ctrl(b'l'));
        }
        if inspect(r).contains(x, y) {
            return self.key(Key::Ctrl(b'i'));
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
    pub fn draw(&self, c: &mut Canvas) {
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
            "OFFLINE     /     BUILT-IN PAGES",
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
            let cols = (bar.w - 44) as usize / advance(COMPACT, b' ') as usize;
            format!("{}|", &s[s.len().saturating_sub(cols)..])
        } else {
            String::from(*url)
        };
        c.text(bar.x + 14, bar.y + 8, &shown, COMPACT, TEXT);
        if self.edit.is_none() {
            c.text(bar.x + bar.w - 69, bar.y + 8, "Ctrl + L", BOLD, DIM);
        }
        c.fill(rect(r.x + 1, r.y + 94, r.w - 2, 1), EDGE);
        c.fill(rect(r.x + 168, r.y + 95, 1, r.h - 96), EDGE);
        for (i, label) in ["Start", "Terminal", "Privacy", "Kernel", "Shortcuts"]
            .iter()
            .enumerate()
        {
            let b = link(r, i);
            let chosen = self.page == i;
            if chosen {
                c.round(b, 8, 0x173c3d)
            }
            c.text(
                b.x + 10,
                b.y + 9,
                &format!("{}    {label}", i + 1),
                BOLD,
                if chosen { MINT } else { DIM },
            );
        }
        let x = r.x + 191;
        let mut y = r.y + 117;
        let (title, body) = if self.blocked {
            (
                "Navigation blocked",
                [
                    "Only the five local addresses in this window are available.",
                    "No DNS request or download was made.",
                    "Press Esc to return to the current page.",
                ],
            )
        } else if self.details {
            (
                "Page inspector",
                [
                    "Source     Embedded text document",
                    "Network    No network interface in normal launches",
                    "Access     No scripts, storage API, clipboard or device bridge",
                ],
            )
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
        if r.h > 430 {
            let card = rect(x, r.y + r.h - 112, r.w - 218, 78);
            c.round(card, 12, PANEL);
            c.text(x + 17, card.y + 14, "Session only", HEAD, MINT);
            c.text(
                x + 17,
                card.y + 43,
                "Close to clear navigation. No web engine loaded.",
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
        b.edit = Some(s.into());
        b.key(Key::Enter);
        assert!(b.blocked && b.edit.is_none() && b.page == 3);
    }
    b.edit = Some("aether://keys".into());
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
