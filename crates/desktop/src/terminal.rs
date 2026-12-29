//! A bounded local command interpreter. No subprocess, host bridge, disk
//! history or escape interpreter. Each tab has its own independent panes.
use super::*;
use alloc::{collections::VecDeque, vec};
use zeroize::{Zeroize, Zeroizing};
const COMMANDS: &[&str] = &[
    "help", "ls", "pwd", "cat", "wc", "head", "tail", "echo", "fetch", "mem", "uptime", "clear",
    "forget", "privacy", "net", "notes", "files", "settings", "study", "build", "focus", "split",
    "newtab", "gxsink", "dir", "type", "touch", "rm", "del", "uname", "ls /tmp", "ls /home",
    "calc",
];
const LIMIT: usize = 256;
const OUTPUT: usize = 128;
const HISTORY: usize = 40;
const TABS: usize = 4;

#[derive(Default)]
pub(super) struct Pane {
    pub line: String,
    prompt: core::cell::Cell<Option<Rect>>,
    pub cursor: usize,
    pub output: VecDeque<(String, u32)>,
    pub scroll: usize,
    pub palette: bool,
    pub quiet: bool,
    pub error: bool,
    history: VecDeque<String>,
    draft: String,
    recall: Option<usize>,
}
impl Drop for Pane {
    fn drop(&mut self) {
        self.line.zeroize();
        self.draft.zeroize();
        self.clear_output();
        for item in &mut self.history {
            item.zeroize();
        }
    }
}
impl Pane {
    fn clear_output(&mut self) {
        for (text, _) in &mut self.output {
            text.zeroize();
        }
        self.output.clear();
    }
    fn reserve_line(&mut self) {
        if self.line.capacity() < LIMIT {
            let mut line = String::with_capacity(LIMIT);
            line.push_str(&self.line);
            self.line.zeroize();
            self.line = line;
        }
    }
    fn push(&mut self, text: String, color: u32) {
        // A line can be as large as a note. Bound bytes as well as entries.
        let mut bytes = self.output.iter().map(|v| v.0.capacity()).sum::<usize>() + text.capacity();
        while self.output.len() >= OUTPUT || bytes > 16384 {
            let Some((mut old, _)) = self.output.pop_front() else {
                break;
            };
            bytes = bytes.saturating_sub(old.capacity());
            old.zeroize();
        }
        self.output.push_back((text, color));
        self.scroll = 0;
    }
    fn set(&mut self, s: String) {
        self.line.zeroize();
        self.line = s;
        self.cursor = self.line.len()
    }
    fn remember(&mut self, cmd: &str) {
        if cmd.starts_with(' ') || self.history.back().is_some_and(|s| s == cmd) {
            return;
        }
        if self.history.len() == HISTORY {
            if let Some(mut old) = self.history.pop_front() {
                old.zeroize();
            }
        }
        self.history.push_back(cmd.into());
    }
    fn navigate(&mut self, k: Key) {
        let n = self.history.len();
        let current = self.recall.unwrap_or(n);
        if current == n {
            self.draft.zeroize();
            self.draft.clone_from(&self.line)
        }
        let next = match k {
            Key::Up => current.saturating_sub(1),
            Key::Ctrl(b'r') => (0..current)
                .rev()
                .find(|&i| self.history[i].contains(&self.draft))
                .unwrap_or(current),
            _ => (current + 1).min(n),
        };
        self.recall = (next < n).then_some(next);
        self.set(self.history.get(next).unwrap_or(&self.draft).clone());
    }
    pub fn suggestion(&self) -> Option<&'static str> {
        if self.line.is_empty() {
            return None;
        }
        COMMANDS
            .iter()
            .copied()
            .chain([
                "cat Study.txt",
                "cat Build.txt",
                "cat Focus.txt",
                "wc Study.txt",
                "wc Build.txt",
                "wc Focus.txt",
            ])
            .find(|s| {
                s.len() > self.line.len()
                    && s[..self.line.len()].eq_ignore_ascii_case(&self.line)
                    && (self.line.contains(' ') || !s.contains(' '))
            })
    }
    fn edit(&mut self, k: Key, clipboard: &mut String) -> &'static str {
        use Key::*;
        if matches!(k, Up | Down | Ctrl(b'r')) {
            self.navigate(k);
            return "";
        }
        if matches!(
            k,
            Text(_) | Back | Delete | Tab | Ctrl(b'u'..=b'w') | ShiftCtrl(b'v')
        ) {
            self.recall = None;
            self.scroll = 0
        }
        match k {
            Text(ch) if (32..=126).contains(&ch) && self.line.len() < LIMIT => {
                self.reserve_line();
                self.line.insert(self.cursor, ch as char);
                self.cursor += 1
            }
            Left => self.cursor = self.cursor.saturating_sub(1),
            Right => self.cursor = (self.cursor + 1).min(self.line.len()),
            WordLeft | Ctrl(b'w') => {
                let end = self.cursor;
                let bytes = self.line.as_bytes();
                while self.cursor > 0 && bytes[self.cursor - 1] == b' ' {
                    self.cursor -= 1
                }
                while self.cursor > 0 && bytes[self.cursor - 1] != b' ' {
                    self.cursor -= 1
                }
                if k == Ctrl(b'w') {
                    self.line.replace_range(self.cursor..end, "")
                }
            }
            WordRight => {
                let bytes = self.line.as_bytes();
                while self.cursor < bytes.len() && bytes[self.cursor] != b' ' {
                    self.cursor += 1
                }
                while self.cursor < bytes.len() && bytes[self.cursor] == b' ' {
                    self.cursor += 1
                }
            }
            Home | Ctrl(b'a') => self.cursor = 0,
            End | Ctrl(b'e') => self.cursor = self.line.len(),
            PgUp => self.scroll = (self.scroll + 4).min(self.output.len().saturating_sub(1)),
            PgDown => self.scroll = self.scroll.saturating_sub(4),
            Back if self.cursor > 0 => {
                self.cursor -= 1;
                self.line.remove(self.cursor);
            }
            Delete if self.cursor < self.line.len() => {
                self.line.remove(self.cursor);
            }
            Ctrl(b'l') => {
                self.clear_output();
                self.scroll = 0;
                self.quiet = true
            }
            Ctrl(b'u' | b'c') | Esc => {
                self.set(String::new());
                self.recall = None;
                self.draft.zeroize();
                self.scroll = 0;
                self.palette = false
            }
            Tab => {
                if let Some(first) = self.suggestion() {
                    self.set(first.into())
                }
            }
            ShiftCtrl(b'p') => self.palette = !self.palette,
            ShiftCtrl(b'c') => {
                clipboard.zeroize();
                clipboard.clone_from(&self.line);
                return "Copied input";
            }
            ShiftCtrl(b'v') | Ctrl(b'v') => {
                if !clipboard.bytes().all(|b| (32..=126).contains(&b)) {
                    return "Blocked multiline paste";
                }
                if self.line.len() + clipboard.len() > LIMIT {
                    return "Paste too long";
                }
                self.reserve_line();
                self.line.insert_str(self.cursor, clipboard);
                self.cursor += clipboard.len();
            }
            _ => (),
        }
        ""
    }
}
#[derive(Default)]
struct TabState {
    panes: Vec<Pane>,
    selected: usize,
}
impl TabState {
    fn new() -> Self {
        Self {
            panes: vec![Pane::default()],
            selected: 0,
        }
    }
}
pub(super) struct Terminal {
    tabs: Vec<TabState>,
    pub tab: usize,
    pub tip: &'static str,
}
impl Terminal {
    pub fn new(build: bool) -> Self {
        let mut s = Self {
            tabs: vec![TabState::new()],
            tab: 0,
            tip: "",
        };
        if build {
            s.split();
            s.tabs[0].selected = 0;
            s.tabs.push(TabState::new())
        }
        s
    }
    // Line editing without a mode change leaves the transcript and tabs intact.
    pub fn prompt_damage(&self, k: Key) -> Option<Rect> {
        let p = self.pane();
        if self.tip.is_empty()
            && !p.palette
            && p.scroll == 0
            && matches!(
                k,
                Key::Text(_)
                    | Key::Left
                    | Key::Right
                    | Key::WordLeft
                    | Key::WordRight
                    | Key::Home
                    | Key::End
                    | Key::Back
                    | Key::Delete
                    | Key::Up
                    | Key::Down
            )
        {
            p.prompt.get()
        } else {
            None
        }
    }
    pub fn pane(&self) -> &Pane {
        let t = &self.tabs[self.tab];
        &t.panes[t.selected]
    }
    fn current(&mut self) -> &mut Pane {
        let t = &mut self.tabs[self.tab];
        &mut t.panes[t.selected]
    }
    pub fn count(&self) -> usize {
        self.tabs.len()
    }
    pub fn panes(&self) -> &[Pane] {
        &self.tabs[self.tab].panes
    }
    pub fn selected(&self) -> usize {
        self.tabs[self.tab].selected
    }
    fn split(&mut self) {
        let t = &mut self.tabs[self.tab];
        if t.panes.len() == 1 {
            t.panes.push(Pane::default());
            t.selected = 1
        } else {
            t.selected = 1 - t.selected
        }
    }
    fn add(&mut self) {
        if self.tabs.len() == TABS {
            self.tip = "Four tabs open";
            return;
        }
        self.tab = self.tabs.len();
        self.tabs.push(TabState::new())
    }
    fn close(&mut self) {
        let t = &mut self.tabs[self.tab];
        if t.panes.len() > 1 {
            t.panes.remove(t.selected);
            t.selected = 0
        } else if self.tabs.len() > 1 {
            self.tabs.remove(self.tab);
            self.tab = self.tab.min(self.tabs.len() - 1)
        } else {
            *self = Self::new(false)
        }
    }
    pub fn change(&mut self, k: Key, clipboard: &mut String) {
        self.tip = "";
        match k {
            Key::ShiftCtrl(b't') => self.add(),
            Key::ShiftCtrl(b'd') => self.split(),
            Key::ShiftCtrl(b'w') => self.close(),
            Key::ShiftCtrl(b'k') => self.forget(clipboard),
            Key::Ctrl(n @ b'1'..=b'4') if ((n - b'1') as usize) < self.tabs.len() => {
                self.tab = (n - b'1') as usize
            }
            _ => self.tip = self.current().edit(k, clipboard),
        }
    }
    fn forget(&mut self, clipboard: &mut String) {
        *self = Self::new(false);
        clipboard.zeroize();
        clipboard.shrink_to_fit();
        self.tip = "Session cleared"
    }
    pub fn visible_split(&self, r: Rect) -> bool {
        self.panes().len() == 2 && r.h >= 365
    }
    pub fn bounds(&self, r: Rect, i: usize) -> Rect {
        let h = r.h - 118;
        let split = self.visible_split(r);
        let dy = if i == 1 && split { h / 2 } else { 0 };
        rect(
            r.x + 3,
            r.y + 86 + dy,
            r.w - 6,
            if split && i == 0 { h / 2 } else { h - dy },
        )
    }
    pub fn tab_width(&self, r: Rect) -> i32 {
        ((r.w - 147) / self.count() as i32).min(113)
    }
    pub fn click(&mut self, r: Rect, x: i32, y: i32) {
        self.tip = "";
        if y < r.y + 86 {
            let tab_w = self.tab_width(r);
            let dx = x - r.x - 10;
            let after = tab_w * self.count() as i32;
            if dx >= 0 && dx < after {
                self.tab = (dx / tab_w) as usize
            } else if dx >= after && dx < after + 40 {
                self.add()
            } else if dx >= after + 40 && dx < after + 80 {
                self.split()
            } else if dx >= after + 80 && dx < after + 120 {
                self.close()
            }
        } else if y < r.y + r.h - 32 && self.visible_split(r) {
            self.tabs[self.tab].selected = usize::from(y >= self.bounds(r, 1).y)
        }
    }
}
impl Desktop {
    pub(super) fn home_result(&mut self, saved: bool) {
        let p = self.spaces[self.space].terminal.current();
        p.error = !saved;
        if saved {
            p.push("Saved to /home (unencrypted).".into(), MINT)
        } else {
            p.push("Disk error. Restart to check /home.".into(), GOLD)
        }
    }
    pub(super) fn command(&mut self, worker: impl FnOnce(&str) -> Option<u64>) {
        let private = !self.spaces[self.space].note.persistent;
        let t = &mut self.spaces[self.space].terminal;
        t.tip = "";
        let p = t.current();
        if p.palette {
            if let Some(s) = p.suggestion() {
                p.set(s.into())
            }
            p.palette = false;
            return;
        }
        let raw = Zeroizing::new(core::mem::take(&mut p.line));
        p.cursor = 0;
        p.draft.zeroize();
        p.recall = None;
        p.scroll = 0;
        let line = raw.trim();
        if line.is_empty() {
            return;
        }
        if line == "forget" {
            t.forget(&mut self.clipboard);
            return;
        }
        if private {
            p.clear_output();
            p.quiet = true;
        } else {
            p.remember(&raw);
            p.push(format!("> {line}"), MINT);
        }
        p.error = false;
        match line {
            "help" => {
                p.push(
                    "ls  pwd  cat  wc  head  tail  echo  fetch  mem  uptime".into(),
                    LILAC,
                );
                p.push("study  build  focus  notes  files  settings".into(), TEXT);
                p.push("split  newtab  net  privacy  forget  gxsink".into(), TEXT);
                p.push(
                    "dir /tmp   echo hi > /tmp/demo   type /tmp/demo".into(),
                    TEXT,
                );
                p.push("calc   touch /tmp/file   rm /tmp/file   uname".into(), TEXT);
                if !private {
                    p.push("echo hello > /home/demo   (unencrypted)".into(), GOLD)
                }
                p.push(
                    if private {
                        "Tab complete   Recall off   Ctrl+Shift+P commands"
                    } else {
                        "Tab complete   Ctrl+R recall   Ctrl+Shift+P commands"
                    }
                    .into(),
                    DIM,
                );
            }
            "calc" => self.show_calc(),
            "gxsink" => self.browse(),
            "uname" | "uname -a" => p.push(
                format!("Aether {} x86_64", env!("CARGO_PKG_VERSION")),
                LILAC,
            ),
            "ls /" | "dir /" => p.push(
                if self.home.is_some() {
                    "home    notes    system    tmp"
                } else {
                    "notes    system    tmp"
                }
                .into(),
                LILAC,
            ),
            "ls /system" | "dir /system" => p.push(
                aether_memory::service::names()
                    .collect::<Vec<_>>()
                    .join("    "),
                LILAC,
            ),
            "ls /home" | "dir /home" => match &self.home {
                Some(h) => p.push(h.list(), LILAC),
                None => p.push("Home is not mounted.".into(), GOLD),
            },
            "ls /tmp" | "dir /tmp" => p.push(self.scratch.list(), LILAC),
            _ if line.starts_with("touch ")
                || line.starts_with("rm ")
                || line.starts_with("del ")
                || (line.starts_with("echo ")
                    && (line.contains(" > ") || line.contains(" >> "))) =>
            {
                let (_, path) = line.rsplit_once(' ').unwrap_or(("", line));
                if path.starts_with("/home/") {
                    let result =
                        self.home
                            .clone()
                            .ok_or("Home is not mounted.")
                            .and_then(|mut files| {
                                files.edit_at(line, "/home/")?;
                                let record = files.pack()?;
                                Ok((files, record))
                            });
                    match result {
                        Ok(save) => self.staged = Some(save),
                        Err(e) => {
                            p.error = true;
                            p.push(e.into(), GOLD)
                        }
                    }
                    return;
                }
                match self.scratch.edit(line) {
                    Ok(msg) => p.push(msg.into(), MINT),
                    Err(msg) => {
                        p.error = true;
                        p.push(msg.into(), GOLD)
                    }
                }
            }
            "dir" | "dir /notes" | "ls /notes" | "ls" => {
                p.push("Study.txt   Build.txt   Focus.txt".into(), LILAC)
            }
            "pwd" => p.push("/notes".into(), TEXT),
            "fetch" => p.push(
                format!(
                    "Aether OS {}   x86_64   {}x{}",
                    env!("CARGO_PKG_VERSION"),
                    self.w,
                    self.h
                ),
                LILAC,
            ),
            "mem" => p.push(
                format!(
                    "Free {} MiB   Heap {} KiB used",
                    self.stats.free >> 20,
                    self.stats.used >> 10
                ),
                TEXT,
            ),
            "uptime" => p.push(format!("{} seconds", self.stats.seconds), TEXT),
            "clear" => {
                p.clear_output();
                p.scroll = 0;
                p.quiet = true
            }
            "net" if self.role == SHELL => {
                p.push("Terminal has no network permission.".into(), MINT);
                p.push(
                    "Alt + G opens Gxsink. Ctrl + I inspects the connection.".into(),
                    TEXT,
                );
            }
            "net" => match self.resolver {
                Some(r) if reader::native(r) => {
                    p.push("Aether IPv4 TCP / PCnet / TLS 1.3".into(), MINT);
                    p.push(format!("{r} DNS over HTTPS"), TEXT);
                    p.push(format!("Reader status  {}", self.net_state), TEXT);
                    p.push("RAM only / no host browser helper".into(), DIM);
                }
                Some(LAB) => p.push("Private TCP lab only. No public route.".into(), GOLD),
                Some(r) => p.push(format!("Windows Reader helper / {r} DNS"), GOLD),
                None => p.push("Offline. No public route.".into(), TEXT),
            },
            "privacy" => {
                p.push(
                    if private {
                        if self.resolver == Some(LAB) {
                            "Local TCP lab. Test traffic is recorded."
                        } else if self.resolver.is_some_and(reader::native) {
                            "Native HTTPS. Sites see your public IP."
                        } else if self.resolver.is_some() {
                            "RAM only. HTTPS reader available via Windows."
                        } else {
                            "RAM only. Recall off. Only latest output retained."
                        }
                    } else {
                        "Offline. Terminal history stays in this session."
                    }
                    .into(),
                    MINT,
                );
                p.push("forget clears tabs and the guest clipboard.".into(), TEXT)
            }
            "notes" => self.open(NOTES),
            "files" => self.open(FILES),
            "settings" => self.open(SETTINGS),
            "study" => self.workspace(0),
            "build" => self.workspace(1),
            "focus" => self.workspace(2),
            "split" => t.split(),
            "newtab" => t.add(),
            "echo" => p.push(String::new(), TEXT),
            _ if line.starts_with("echo ") => p.push(line[5..].into(), TEXT),
            _ if line.starts_with("cat ")
                || line.starts_with("type ")
                || line.starts_with("wc ")
                || line.starts_with("head ")
                || line.starts_with("tail ") =>
            {
                let name = line.split_once(' ').unwrap().1.trim();
                let text = Zeroizing::new(if let Some(data) = aether_memory::service::read(name) {
                    String::from(data)
                } else if let Some(n) = name.strip_prefix("/home/") {
                    match self.home.as_ref().and_then(|h| h.lookup(n).ok()) {
                        Some(s) => String::from(s),
                        None => {
                            p.error = true;
                            p.push("Home file unavailable.".into(), GOLD);
                            return;
                        }
                    }
                } else if name.starts_with("/tmp/") {
                    match self.scratch.read(name) {
                        Ok(data) => String::from(data),
                        Err(msg) => {
                            p.error = true;
                            p.push(msg.into(), GOLD);
                            return;
                        }
                    }
                } else {
                    if self.role == SHELL {
                        p.push("Private to Notes. Press Alt + N to open it.".into(), GOLD);
                        return;
                    }
                    let name = name.strip_prefix("/notes/").unwrap_or(name);
                    let Some(i) = SPACES
                        .iter()
                        .position(|s| name.eq_ignore_ascii_case(&format!("{s}.txt")))
                    else {
                        p.error = true;
                        p.push("Unknown note. Use ls.".into(), GOLD);
                        return;
                    };
                    self.spaces[i].note.text.clone()
                });
                let p = self.spaces[self.space].terminal.current();
                let text = if line.starts_with("cat ") || line.starts_with("type ") {
                    text.as_str()
                } else {
                    let Some(report) =
                        worker(&text).and_then(|n| aether_memory::text_tools::validate(n, &text))
                    else {
                        p.error = true;
                        p.push("Text worker failed.".into(), GOLD);
                        return;
                    };
                    if line.starts_with("wc ") {
                        let plural = |n: usize| if n == 1 { "" } else { "s" };
                        p.push(
                            format!(
                                "{} line{}  {} word{}  {} byte{}",
                                report.lines,
                                plural(report.lines),
                                report.words,
                                plural(report.words),
                                text.len(),
                                plural(text.len())
                            ),
                            TEXT,
                        );
                        return;
                    } else if line.starts_with("head ") {
                        &text[..report.head_end]
                    } else {
                        &text[report.tail_start..]
                    }
                };
                if text.is_empty() {
                    p.push("Empty file".into(), DIM)
                } else {
                    let limit = if line.starts_with("head ") || line.starts_with("tail ") {
                        10
                    } else {
                        usize::MAX
                    };
                    for row in text.lines().take(limit) {
                        p.push(row.into(), TEXT)
                    }
                }
            }
            _ => {
                p.error = true;
                p.push("Unknown command. Type help.".into(), GOLD)
            }
        }
    }
}

pub(super) fn draw(c: &mut Canvas, r: Rect, t: &Terminal, focused: bool, private: bool) {
    let clip = c.clip;
    let y = r.y + TITLEBAR;
    let w = t.tab_width(r);
    c.fill(rect(r.x + 1, y, r.w - 2, 42), 0x16191e);
    c.fill(rect(r.x, y + 41, r.w, 1), EDGE);
    for i in 0..t.count() {
        let b = rect(r.x + 10 + i as i32 * w, y, w, 40);
        let color = if i == t.tab { TEXT } else { DIM };
        let label = if w < 68 {
            format!("{}", i + 1)
        } else {
            ["shell", "tools", "shell 3", "shell 4"][i].into()
        };
        c.center(b, &label, if w < 88 { BOLD } else { LABEL }, color);
        if i == t.tab {
            c.fill(rect(b.x + 5, y + 39, w - 10, 3), MINT)
        }
    }
    let x = r.x + 10 + t.count() as i32 * w;
    c.fill(rect(x + 19, y + 13, 2, 16), DIM);
    c.fill(rect(x + 12, y + 20, 16, 2), DIM);
    c.round(rect(x + 50, y + 13, 20, 16), 3, DIM);
    c.fill(rect(x + 52, y + 15, 7, 12), INK);
    c.fill(rect(x + 61, y + 15, 7, 12), INK);
    c.line(x + 94, y + 15, x + 106, y + 27, 1, DIM);
    c.line(x + 106, y + 15, x + 94, y + 27, 1, DIM);
    if r.w > 800 {
        c.text(
            r.x + r.w - 195,
            y + 12,
            "Ctrl + Shift + P    Commands",
            SMALL,
            DIM,
        );
    }
    for (i, p) in t.panes().iter().enumerate() {
        if !t.visible_split(r) && i != t.selected() {
            continue;
        }
        let b = t.bounds(r, i);
        c.clip = b.intersect(clip);
        if c.clip.w > 0 && c.clip.h > 0 {
            draw_pane(c, p, b, focused && i == t.selected(), i, private)
        }
        c.clip = clip;
    }
    if t.visible_split(r) {
        let b = t.bounds(r, 1);
        c.fill(rect(b.x, b.y, b.w, 1), 0x30353c);
    }
    let bottom = r.y + r.h - 32;
    c.fill(rect(r.x + 1, bottom, r.w - 2, 1), EDGE);
    c.dot(
        r.x + 22,
        bottom + 16,
        4,
        if t.pane().error { GOLD } else { MINT },
    );
    let status = if !t.tip.is_empty() {
        t.tip
    } else if t.pane().scroll != 0 {
        "Scrollback    PgDn"
    } else if t.pane().error {
        "Command failed"
    } else {
        "Local"
    };
    c.text(r.x + 35, bottom + 7, status, BOLD, DIM);
    if r.w >= 620 {
        c.text(
            r.x + r.w - 348,
            bottom + 7,
            if private {
                "Recall off    /    Ctrl + Shift + K to clear"
            } else {
                "History in RAM    /    Ctrl + Shift + K to forget"
            },
            SMALL,
            DIM,
        );
    }
    c.text(r.x + r.w - 76, bottom + 7, "ASCII", BOLD, DIM);
}
fn draw_pane(c: &mut Canvas, p: &Pane, b: Rect, active: bool, index: usize, private: bool) {
    let wide = b.w >= 610;
    let font = if wide { MONO } else { COMPACT };
    let cell = advance(font, b' ');
    let line = if wide { 29 } else { 23 };
    let x = b.x + if wide { 26 } else { 15 };
    let top = b.y + if b.h > 180 { 19 } else { 9 };
    let cols = ((b.w - 2 * (x - b.x)) / cell).max(8) as usize;
    let rows = ((b.y + b.h - top - 5) / line).max(2);
    let mut y = top;
    if active {
        c.fill(rect(b.x, b.y + 12, 2, 24), MINT)
    }
    if p.palette {
        c.text(x, y, "COMMANDS    /    Enter to complete", BOLD, MINT);
        y += line;
        for cmd in COMMANDS
            .iter()
            .filter(|s| s.starts_with(&p.line))
            .take((rows - 2) as usize)
        {
            c.text(x, y, cmd, font, LILAC);
            y += line;
        }
    } else if p.output.is_empty() {
        if !p.quiet && rows >= 4 {
            c.text(x, y, "dev", font, MINT);
            c.text(x + cell * 5, y, "/notes", font, LILAC);
            y += line;
            if index == 0 {
                c.text(
                    x,
                    y,
                    if wide {
                        "Study.txt    Build.txt    Focus.txt"
                    } else {
                        "ls    cat    wc    help"
                    },
                    font,
                    TEXT,
                );
                y += line;
                if rows >= 6 {
                    c.text(
                        x,
                        y,
                        if private {
                            "Tab  complete    Recall off"
                        } else if wide {
                            "Tab  complete     Ctrl+R  history     help  commands"
                        } else {
                            "Tab  complete    Ctrl+R  recall"
                        },
                        COMPACT,
                        DIM,
                    );
                    y += line
                }
            } else {
                c.text(
                    x,
                    y,
                    if wide {
                        "Ctrl+Shift+T  new tab     Ctrl+Shift+D  switch pane"
                    } else {
                        "help   /   commands"
                    },
                    COMPACT,
                    DIM,
                );
                y += line;
            }
            y += line / 3;
        }
    } else {
        let mut visible = Vec::new();
        for (value, color) in p.output.iter().rev().skip(p.scroll) {
            if value.is_empty() {
                visible.push(("", *color))
            }
            for chunk in value.as_bytes().chunks(cols).rev() {
                if visible.len() >= rows as usize - 1 {
                    break;
                }
                visible.push((core::str::from_utf8(chunk).unwrap_or("?"), *color));
            }
            if visible.len() >= rows as usize - 1 {
                break;
            }
        }
        for (text, color) in visible.into_iter().rev() {
            c.text(x, y, text, font, color);
            y += line;
        }
    }
    y = y.min(b.y + b.h - line - 3);
    p.prompt
        .set(Some(rect(b.x, y - 4, b.w, line + 6).intersect(b)));
    let begin = p.cursor.saturating_sub(cols - 4);
    let end = p.line.len().min(begin + cols - 2);
    let start = x + cell * 2;
    c.text(x, y, ">", font, if active { MINT } else { DIM });
    c.text(start, y, &p.line[begin..end], font, TEXT);
    let cursor = start + cell * (p.cursor - begin) as i32;
    if active && p.cursor == p.line.len() {
        if let Some(s) = p.suggestion() {
            c.text(cursor, y, &s[p.line.len()..], font, 0x68768c);
        }
    }
    if active {
        c.fill(
            rect(
                cursor,
                y + 1,
                if p.cursor == p.line.len() && p.suggestion().is_none() {
                    cell - 1
                } else {
                    2
                },
                line - 6,
            ),
            MINT,
        )
    }
}
