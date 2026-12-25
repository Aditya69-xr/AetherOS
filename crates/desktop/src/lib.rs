#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
mod editor;
pub mod input;
mod paint;
mod session;
mod view;
use alloc::{format, string::String, vec::Vec};
use editor::Editor;
use input::{Key, Motion};
use paint::*;
use session::layout_button;

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub usable: usize,
    pub free: usize,
    pub heap: usize,
    pub used: usize,
    pub seconds: u64,
}

const SPACES: [&str; 3] = ["Study", "Build", "Focus"];
const APPS: [&str; 4] = ["Notes", "Terminal", "Files", "Settings"];
const NOTES: usize = 0;
const TERM: usize = 1;
const FILES: usize = 2;
const SETTINGS: usize = 3;
const TOP: i32 = 50;
const DOCK: i32 = 68;
const TITLEBAR: i32 = 44;
#[derive(Default, Clone, Copy)]
struct Window {
    r: Rect,
    restore: Option<Rect>,
    hidden: bool,
}
struct Workspace {
    win: [Window; 4],
    order: Vec<usize>,
    note: Editor,
    command: String,
    history: Vec<String>,
    last: String,
}
impl Workspace {
    fn new(w: i32, h: i32, id: usize) -> Self {
        let (x, y) = (DOCK + (w - DOCK) / 20, TOP + (h - TOP) / 5);
        let mut s = Self {
            win: [Window::default(); 4],
            order: Vec::new(),
            note: Editor::default(),
            command: String::new(),
            history: Vec::new(),
            last: String::new(),
        };
        let note_w = ((w - DOCK) * 49 / 100).max(400);
        let note_h = ((h - TOP) * 66 / 100).max(290);
        let term_w = ((w - DOCK) * 38 / 100).max(365);
        let term_h = ((h - TOP) * 51 / 100).max(275);
        for (a, r) in [
            (NOTES, rect(x, y, note_w, note_h)),
            (TERM, rect(w - term_w - 42, h - term_h - 55, term_w, term_h)),
            (FILES, rect(x + 50, y + 26, 470, 345)),
            (SETTINGS, rect(w / 2 - 210, h / 2 - 145, 475, 350)),
        ] {
            s.win[a].r = fit(r, w, h);
        }
        match id {
            0 => {
                if w >= 1080 {
                    s.order.push(TERM)
                }
                s.order.push(NOTES)
            }
            1 => {
                s.win[TERM].r = fit(rect(w / 6, h / 5, w * 2 / 3, h * 2 / 3), w, h);
                s.order.push(TERM)
            }
            _ => {
                s.win[NOTES].r = fit(rect(w / 5, h / 6, w * 2 / 3, h * 3 / 4), w, h);
                s.order.push(NOTES)
            }
        }
        s
    }
    fn active(&self) -> Option<usize> {
        self.order
            .iter()
            .rev()
            .copied()
            .find(|&i| !self.win[i].hidden)
    }
    fn open(&mut self, app: usize) {
        self.order.retain(|&a| a != app);
        self.order.push(app);
        self.win[app].hidden = false;
    }
    fn print(&mut self, s: String) {
        if self.history.len() == 64 {
            self.history.remove(0);
        }
        self.history.push(s);
    }
}
fn fit(mut r: Rect, w: i32, h: i32) -> Rect {
    r.w = r.w.clamp(324, w - DOCK - 12);
    r.h = r.h.clamp(270, h - TOP - 12);
    r.x = r.x.clamp(DOCK + 6, w - r.w - 6);
    r.y = r.y.clamp(TOP + 6, h - r.h - 6);
    r
}
#[derive(Clone, Copy)]
struct Drag {
    app: usize,
    dx: i32,
    dy: i32,
    resize: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Damage {
    None,
    Clock,
    Full,
}
pub struct Desktop {
    canvas: Canvas,
    background: Vec<u32>,
    w: i32,
    h: i32,
    spaces: [Workspace; 3],
    space: usize,
    x: i32,
    y: i32,
    buttons: u8,
    drag: Option<Drag>,
    menu: bool,
    memory: bool,
    theme: usize,
    speed: i32,
    clipboard: String,
    stats: Stats,
    dirty: bool,
    pending_layout: Option<String>,
    status: &'static str,
}
impl Desktop {
    pub fn new(w: i32, h: i32, stats: Stats) -> Self {
        assert!((640..=1920).contains(&w) && (400..=1080).contains(&h));
        let mut background = alloc::vec![0;(w*h) as usize];
        wallpaper(w, h, 0, &mut background);
        Self {
            canvas: Canvas::new(w, h),
            background,
            w,
            h,
            spaces: core::array::from_fn(|i| Workspace::new(w, h, i)),
            space: 0,
            x: w / 2,
            y: h / 2,
            buttons: 0,
            drag: None,
            menu: false,
            memory: false,
            theme: 0,
            speed: 1,
            clipboard: String::new(),
            stats,
            dirty: true,
            pending_layout: None,
            status: "",
        }
    }
    pub fn load_notes(&mut self, notes: [Option<String>; 3]) {
        for (s, text) in self.spaces.iter_mut().zip(notes) {
            s.note.persistent = true;
            s.note.saved = text;
            s.note.restore();
        }
        self.dirty = true;
    }
    pub fn save_pending(&mut self, mut save: impl FnMut(usize, &str) -> bool) {
        if let Some(description) = self.pending_layout.take() {
            self.status = if !save(3, &description) {
                "Layout save failed"
            } else if description.is_empty() {
                "Defaults on next boot"
            } else {
                "Saved for next boot"
            };
            self.dirty = true;
        }
        for (id, s) in self.spaces.iter_mut().enumerate() {
            if core::mem::take(&mut s.note.pending) {
                s.note.failed = !save(id, &s.note.text);
                if !s.note.failed {
                    s.note.saved = Some(s.note.text.clone())
                }
                self.dirty = true;
            }
        }
    }
    pub fn pixels(&self) -> &[u32] {
        &self.canvas.data
    }
    pub fn pointer(&self) -> (usize, usize) {
        (self.x as usize, self.y as usize)
    }
    pub fn redraw(&mut self, stats: Stats) -> Damage {
        let clock = self.stats.seconds != stats.seconds;
        self.stats = stats;
        if self.dirty || (self.memory && clock) {
            self.paint();
            self.dirty = false;
            Damage::Full
        } else if clock {
            view::uptime(&mut self.canvas, stats.seconds);
            Damage::Clock
        } else {
            Damage::None
        }
    }
    fn workspace(&mut self, i: usize) {
        self.space = i;
        self.drag = None;
        self.menu = false;
        self.memory = false;
    }
    fn open(&mut self, i: usize) {
        self.spaces[self.space].open(i);
        self.memory = false;
        self.menu = false;
    }
    fn maximize(&mut self, a: usize) {
        let win = &mut self.spaces[self.space].win[a];
        if let Some(r) = win.restore.take() {
            win.r = r
        } else {
            win.restore = Some(win.r);
            win.r = fit(rect(DOCK + 6, TOP + 6, self.w, self.h), self.w, self.h)
        }
    }
    fn tile(&mut self) {
        let s = &mut self.spaces[self.space];
        let mut n = 0;
        for &a in s.order.iter().rev() {
            if !s.win[a].hidden {
                n += 1
            }
        }
        if n == 0 {
            return;
        }
        let cols = if n > 1 && self.w >= 760 { 2 } else { 1 };
        let rows = if n > 2 && self.h >= 620 { 2 } else { 1 };
        let width = (self.w - DOCK - 12) / cols;
        let height = (self.h - TOP - 12) / rows;
        for (j, a) in s
            .order
            .iter()
            .rev()
            .copied()
            .filter(|&a| !s.win[a].hidden)
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            let i = j as i32;
            let win = &mut s.win[a];
            win.restore.get_or_insert(win.r);
            win.r = fit(
                rect(
                    DOCK + 10 + (i % cols) * width,
                    TOP + 10 + ((i / cols) % rows) * height,
                    width - 8,
                    height - 8,
                ),
                self.w,
                self.h,
            );
        }
    }
    pub fn key(&mut self, k: Key) {
        use Key::*;
        self.dirty = true;
        self.drag = None;
        match k {
            Alt(n @ b'1'..=b'3') => self.workspace((n - b'1') as usize),
            Alt(b'n') => self.open(NOTES),
            Alt(b't') => self.open(TERM),
            Alt(b'f') => self.open(FILES),
            Alt(b's') => self.open(SETTINGS),
            Alt(b'm') => {
                self.menu = false;
                self.memory = !self.memory
            }
            Alt(b'l') => self.tile(),
            Menu => {
                self.menu = !self.menu;
                self.memory = false
            }
            Esc if self.menu || self.memory => {
                self.menu = false;
                self.memory = false
            }
            _ if self.menu => {
                if let Text(n @ b'1'..=b'4') = k {
                    self.open((n - b'1') as usize)
                }
            }
            _ if self.memory => (),
            _ => {
                let s = &mut self.spaces[self.space];
                if k == Tab {
                    if let Some(a) = s.order.iter().copied().find(|&a| !s.win[a].hidden) {
                        s.open(a)
                    }
                    return;
                }
                let Some(a) = s.active() else { return };
                if matches!(k, Close | Alt(b'w')) {
                    s.order.retain(|&v| v != a);
                    return;
                }
                if k == Alt(b'h') {
                    s.win[a].hidden = true;
                    return;
                }
                if k == Alt(b'x') {
                    self.maximize(a);
                    return;
                }
                match a {
                    NOTES => s.note.key(k, s.win[a].r.w - 52, &mut self.clipboard),
                    TERM => match k {
                        Enter => self.command(),
                        Back => {
                            s.command.pop();
                        }
                        Up => s.command.clone_from(&s.last),
                        Down | Esc => s.command.clear(),
                        Text(c) if c.is_ascii() && s.command.len() < 80 => {
                            s.command.push(c as char)
                        }
                        _ => (),
                    },
                    FILES => {
                        if let Text(n @ b'1'..=b'3') = k {
                            self.workspace((n - b'1') as usize);
                            self.open(NOTES)
                        }
                    }
                    SETTINGS => match k {
                        Text(n @ b'1'..=b'3') => self.set_theme((n - b'1') as usize),
                        Ctrl(b's') => self.request_layout(false),
                        _ => (),
                    },
                    _ => (),
                }
            }
        }
    }
    fn set_theme(&mut self, t: usize) {
        self.status = "";
        if self.theme != t {
            self.theme = t;
            wallpaper(self.w, self.h, t, &mut self.background)
        }
    }
    fn command(&mut self) {
        let s = &mut self.spaces[self.space];
        let cmd = core::mem::take(&mut s.command);
        let line = cmd.trim();
        if line.is_empty() {
            return;
        }
        s.last = cmd.clone();
        s.print(format!("> {line}"));
        match line {
            "help" => {
                s.print("fetch  mem  uptime  echo  clear".into());
                s.print("notes  files  settings  study  build  focus".into())
            }
            "fetch" => {
                s.print(format!("Aether OS {}   x86_64", env!("CARGO_PKG_VERSION")));
                s.print(format!(
                    "{} x {}   /   {}",
                    self.w, self.h, SPACES[self.space]
                ))
            }
            "mem" => s.print(format!(
                "Free {} MiB   Heap {} KiB used",
                self.stats.free >> 20,
                self.stats.used >> 10
            )),
            "uptime" => s.print(format!("{} seconds", self.stats.seconds)),
            "clear" => {
                s.history.clear();
                s.print(String::new())
            }
            "notes" => self.open(NOTES),
            "files" => self.open(FILES),
            "settings" => self.open(SETTINGS),
            "study" => self.workspace(0),
            "build" => self.workspace(1),
            "focus" => self.workspace(2),
            _ if line.starts_with("echo ") => s.print(line[5..].into()),
            _ => s.print("Unknown command. Type help.".into()),
        }
    }
    pub fn cancel_input(&mut self) {
        self.drag = None;
        self.buttons = 0;
    }
    pub fn motion(&mut self, m: Motion) {
        self.x = (self.x + m.dx * self.speed).clamp(0, self.w - 1);
        self.y = (self.y + m.dy * self.speed).clamp(0, self.h - 1);
        let press = m.buttons & !self.buttons;
        self.buttons = m.buttons;
        if m.buttons & 1 == 0 {
            self.drag = None
        }
        if press & 2 != 0 {
            self.menu = !self.menu;
            self.memory = false;
            self.dirty = true
        }
        if press & 1 != 0 {
            self.dirty = true;
            self.click()
        }
        if let Some(d) = self.drag {
            let win = &mut self.spaces[self.space].win[d.app];
            let r = &mut win.r;
            if d.resize {
                r.w = (self.x - d.dx).clamp(324, self.w - r.x - 6);
                r.h = (self.y - d.dy).clamp(270, self.h - r.y - 6);
            } else {
                r.x = self.x - d.dx;
                r.y = self.y - d.dy
            }
            *r = fit(*r, self.w, self.h);
            self.dirty = true;
        }
    }
    fn click(&mut self) {
        let (x, y) = (self.x, self.y);
        if y < TOP {
            self.menu = false;
            for i in 0..3 {
                if tab(self.w, i).contains(x, y) {
                    self.workspace(i);
                    return;
                }
            }
            if memory_btn(self.w).contains(x, y) {
                self.memory = !self.memory;
                return;
            }
            self.memory = false;
            if tile_btn(self.w).contains(x, y) {
                self.tile()
            }
            return;
        }
        if x < DOCK {
            self.memory = false;
            if y < 115 {
                self.menu = !self.menu;
                return;
            }
            self.menu = false;
            for a in 0..4 {
                if dock(a).contains(x, y) {
                    let s = &mut self.spaces[self.space];
                    if s.active() == Some(a) {
                        s.win[a].hidden = true
                    } else {
                        s.open(a)
                    }
                    return;
                }
            }
            return;
        }
        if self.menu {
            self.menu = false;
            for a in 0..4 {
                if menu_item(a).contains(x, y) {
                    self.open(a)
                }
            }
            return;
        }
        if self.memory {
            self.memory = false;
            return;
        }
        let s = &mut self.spaces[self.space];
        let Some(a) = s
            .order
            .iter()
            .rev()
            .copied()
            .find(|&a| !s.win[a].hidden && s.win[a].r.contains(x, y))
        else {
            return;
        };
        s.open(a);
        let r = s.win[a].r;
        let (dx, dy) = (x - r.x, y - r.y);
        if dy < TITLEBAR {
            if dx >= r.w - 42 {
                s.order.retain(|&v| v != a)
            } else if dx >= r.w - 84 {
                self.maximize(a)
            } else if dx >= r.w - 126 {
                s.win[a].hidden = true
            } else if s.win[a].restore.is_none() {
                self.drag = Some(Drag {
                    app: a,
                    dx,
                    dy,
                    resize: false,
                })
            }
            return;
        }
        if dx >= r.w - 22 && dy >= r.h - 22 && s.win[a].restore.is_none() {
            self.drag = Some(Drag {
                app: a,
                dx: x - r.w,
                dy: y - r.h,
                resize: true,
            });
            return;
        }
        match a {
            NOTES => {
                if dy >= r.h - 44 {
                    if dx >= r.w - 104 {
                        s.note.checkpoint()
                    } else if dx >= r.w - 200 {
                        s.note.revert()
                    }
                } else if dy >= 106 {
                    s.note.click(r.w - 52, dx - 26, ((dy - 106) / 24) as usize)
                }
            }
            FILES => {
                for i in 0..3 {
                    if file_row(r, i).contains(x, y) {
                        self.workspace(i);
                        self.open(NOTES);
                        break;
                    }
                }
            }
            SETTINGS => {
                for i in 0..3 {
                    if theme_row(r, i).contains(x, y) {
                        self.set_theme(i);
                        return;
                    }
                }
                if layout_button(r, false).contains(x, y) {
                    self.request_layout(false);
                    return;
                }
                if layout_button(r, true).contains(x, y) {
                    self.request_layout(true);
                    return;
                }
                if speed_btn(r).contains(x, y) {
                    self.status = "";
                    self.speed = 3 - self.speed
                }
            }
            _ => (),
        }
    }
}
fn tab(w: i32, i: usize) -> Rect {
    rect(if w >= 800 { 154 } else { 74 } + i as i32 * 81, 8, 77, 34)
}
fn tile_btn(w: i32) -> Rect {
    rect(w - 306, 8, 74, 34)
}
fn memory_btn(w: i32) -> Rect {
    rect(w - 226, 8, 104, 34)
}
fn dock(a: usize) -> Rect {
    rect(10, 132 + a as i32 * 59, 48, 48)
}
fn menu_item(a: usize) -> Rect {
    rect(94, 127 + a as i32 * 48, 252, 45)
}
fn file_row(r: Rect, i: usize) -> Rect {
    rect(r.x + 18, r.y + 99 + i as i32 * 48, r.w - 36, 43)
}
fn theme_row(r: Rect, i: usize) -> Rect {
    rect(
        r.x + 20 + i as i32 * ((r.w - 40) / 3),
        r.y + 88,
        (r.w - 40) / 3 - 6,
        60,
    )
}
fn speed_btn(r: Rect) -> Rect {
    rect(r.x + r.w - 108, r.y + 160, 84, 32)
}
#[cfg(test)]
mod tests;
