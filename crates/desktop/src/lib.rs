#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;
mod editor;
mod files;
mod gxsink;
pub mod input;
mod paint;
mod ramfs;
mod reader;
pub use reader::{reader_payload, LAB, LAB_URL, NATIVE};
mod session;
mod terminal;
use terminal::Terminal;
mod tools;
pub use tools::{CalcPort, Calculator};
mod video;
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

/// Only one job can be requested by a keystroke. The guest provides a
/// separate address space for each job, while host tests run pure functions.
pub enum Job<'a> {
    Address(&'a str),
    Script(&'a str, &'a mut [u8; 192]),
    Text(&'a str),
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
    explorer: files::Explorer,
    terminal: Terminal,
}
impl Workspace {
    fn new(w: i32, h: i32, id: usize) -> Self {
        let (x, y) = (DOCK + (w - DOCK) / 20, TOP + (h - TOP) / 5);
        let mut s = Self {
            win: [Window::default(); 4],
            order: Vec::new(),
            note: Editor::default(),
            explorer: Default::default(),
            terminal: Terminal::new(id == 1 && w >= 1080 && h >= 650),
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
                if w >= 1080 {
                    let left = w * 65 / 1000;
                    let right = w * 698 / 1000;
                    s.win[TERM].r = fit(
                        rect(left, h * 16 / 100, right - left - w / 26, h * 68 / 100),
                        w,
                        h,
                    );
                    s.win[NOTES].r = fit(
                        rect(right, h * 24 / 100, w - right - w / 30, h * 50 / 100),
                        w,
                        h,
                    );
                    s.order.push(NOTES);
                } else {
                    s.win[TERM].r = fit(rect(DOCK + 12, h / 6, w - DOCK - 24, h * 2 / 3), w, h);
                }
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
    Region(Rect),
    Full,
}
use aether_memory::ui::{EDITOR, FILE_VIEW, SHELL, WEB};
pub struct Desktop {
    role: u32,
    switch: u32,
    notify_clear: bool,
    canvas: Canvas,
    background: Vec<u32>,
    lower: Vec<u32>,
    lower_valid: bool,
    translating: bool,
    w: i32,
    h: i32,
    spaces: [Workspace; 3],
    space: usize,
    x: i32,
    y: i32,
    buttons: u8,
    drag: Option<Drag>,
    resolver: Option<&'static str>,
    net_state: String,
    rtc: Option<u64>,
    sync_at: u64,
    date_open: bool,
    calc: Option<tools::Calculator>,
    request_id: u32,
    video: Option<video::Movie>,
    generation: u64,
    browser: Option<gxsink::Browser>,
    tabs: Vec<gxsink::Browser>,
    home: Option<ramfs::Files>,
    staged: Option<(ramfs::Files, String)>,
    scratch: ramfs::Files,
    reset_armed: bool,
    privacy: bool,
    cleared: bool,
    menu: bool,
    memory: bool,
    theme: usize,
    speed: i32,
    clipboard: String,
    stats: Stats,
    dirty: bool,
    area: Option<Rect>,
    moved: Option<(Rect, Rect)>,
    unchanged: Vec<bool>,
    overlap: Rect,
    pending_layout: Option<String>,
    status: &'static str,
}
impl Desktop {
    pub fn new(w: i32, h: i32, stats: Stats) -> Self {
        assert!((640..=1920).contains(&w) && (400..=1080).contains(&h));
        let mut background = alloc::vec![0;(w*h) as usize];
        wallpaper(w, h, 0, &mut background);
        Self {
            role: 0,
            switch: 0,
            notify_clear: false,
            canvas: Canvas::new(w, h),
            background,
            lower: alloc::vec![0;(w*h) as usize],
            lower_valid: false,
            translating: false,
            w,
            h,
            spaces: core::array::from_fn(|i| Workspace::new(w, h, i)),
            space: usize::from(w >= 1080),
            x: w / 2,
            y: h / 2,
            buttons: 0,
            drag: None,
            resolver: None,
            net_state: "Idle".into(),
            sync_at: 0,
            rtc: Some(20000101 * 100000),
            date_open: false,
            calc: None,
            request_id: 0,
            video: None,
            generation: 0,
            browser: None,
            tabs: Vec::new(),
            home: None,
            staged: None,
            scratch: Default::default(),
            reset_armed: false,
            privacy: false,
            cleared: false,
            menu: false,
            memory: false,
            theme: 0,
            speed: 1,
            clipboard: String::new(),
            stats,
            dirty: true,
            area: None,
            moved: None,
            unchanged: alloc::vec![false;h as usize],
            overlap: Rect::default(),
            pending_layout: None,
            status: "",
        }
    }
    pub fn load_notes(&mut self, notes: [Option<String>; 3]) {
        for (s, text) in self.spaces.iter_mut().zip(notes) {
            s.note.persistent = true;
            zeroize::Zeroize::zeroize(&mut s.note.saved);
            s.note.saved = text;
            s.note.restore();
        }
        self.dirty = true;
    }
    pub fn mount_home(&mut self, record: Option<&str>) {
        if self.spaces[0].note.persistent {
            self.home = record.map_or_else(|| Some(Default::default()), ramfs::Files::unpack);
        }
    }
    pub fn save_pending(&mut self, mut save: impl FnMut(usize, &str) -> bool) {
        if let Some((files, record)) = self.staged.take() {
            let record = zeroize::Zeroizing::new(record);
            let saved = save(4, &record);
            if saved {
                self.home = Some(files);
            } else {
                self.home = None;
            }
            self.home_result(saved);
            self.dirty = true;
        }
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
                    zeroize::Zeroize::zeroize(&mut s.note.saved);
                    s.note.saved = Some(s.note.text.clone())
                }
                self.dirty = true;
            }
        }
    }
    /// Emit bands for the latest region, omitting only pixels compared equal
    /// in the back buffer. Never read from the virtual video device.
    pub fn scanout(&self, area: Rect, mut emit: impl FnMut(Rect)) {
        let mid = area.intersect(self.overlap);
        if mid.w == 0 || mid.h == 0 {
            emit(area);
            return;
        }
        let mut start = area.y;
        let mut y = mid.y;
        while y < mid.y + mid.h {
            if !self.unchanged[y as usize] {
                y += 1;
                continue;
            }
            let top = y;
            while y < mid.y + mid.h && self.unchanged[y as usize] {
                y += 1;
            }
            if top > start {
                emit(rect(area.x, start, area.w, top - start));
            }
            emit(rect(area.x, top, mid.x - area.x, y - top));
            emit(rect(
                mid.x + mid.w,
                top,
                area.x + area.w - mid.x - mid.w,
                y - top,
            ));
            start = y;
        }
        if start < area.y + area.h {
            emit(rect(area.x, start, area.w, area.y + area.h - start));
        }
    }
    pub fn pixels(&self) -> &[u32] {
        &self.canvas.data
    }
    pub fn app_bounds(&self, app: usize) -> (i32, i32, i32, i32) {
        let r = self.spaces[self.space].win[app].r;
        (r.x, r.y, r.w, r.h)
    }
    pub fn pointer(&self) -> (usize, usize) {
        (self.x as usize, self.y as usize)
    }
    fn refresh(&mut self, r: Rect) {
        self.moved = None;
        let r = r.intersect(rect(0, 0, self.w, self.h));
        if r.w > 0 && r.h > 0 {
            self.area = Some(self.area.map_or(r, |a| a.union(r)))
        }
    }
    pub fn redraw(&mut self, stats: Stats) -> Damage {
        self.overlap = Rect::default();
        let clock = self.stats.seconds != stats.seconds;
        self.stats = stats;
        if self.date_open && clock {
            self.refresh(rect(self.w - 268, TOP, 268, 130))
        }
        if self.dirty || (self.memory && clock) {
            self.lower_valid = false;
            self.area = None;
            self.moved = None;
            self.paint(rect(0, 0, self.w, self.h));
            self.dirty = false;
            Damage::Full
        } else if let Some(r) = self.area.take() {
            if self.moved.is_none() {
                self.lower_valid = false
            }
            if let Some((from, to)) = self.moved.take() {
                self.move_surface(r, from.inset(8), to.inset(8))
            } else {
                self.paint(r);
            }
            if clock {
                view::clock(
                    &mut self.canvas,
                    self.rtc,
                    stats.seconds.saturating_sub(self.sync_at),
                )
            }
            Damage::Region(r)
        } else if clock {
            view::clock(
                &mut self.canvas,
                self.rtc,
                stats.seconds.saturating_sub(self.sync_at),
            );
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
    /// Native sessions own one app and its private workspaces. Offline
    /// builds retain the original shared desktop.
    pub fn isolate(&mut self, role: u32, target: u32) {
        assert!(matches!(role, WEB | SHELL | EDITOR));
        self.role = role;
        self.resolver = Some(NATIVE);
        for ws in &mut self.spaces {
            ws.order.clear();
            if role != WEB {
                let app = if role == SHELL { TERM } else { NOTES };
                ws.open(app);
                ws.win[app].r = fit(
                    rect(DOCK + 28, TOP + 36, self.w - DOCK - 56, self.h - TOP - 72),
                    self.w,
                    self.h,
                );
            }
        }
        self.resume_app(target);
    }
    pub fn resume_app(&mut self, target: u32) {
        self.cancel_input();
        self.dirty = true;
        self.lower_valid = false;
        self.area = None;
        self.moved = None;
        self.menu = false;
        self.memory = false;
        self.date_open = false;
        match self.role {
            WEB if self.browser.is_none() => self.browse(),
            EDITOR => self.open(if target == FILE_VIEW { FILES } else { NOTES }),
            SHELL => self.open(TERM),
            _ => (),
        }
    }
    pub fn take_switch(&mut self) -> u32 {
        if self.role == WEB && self.browser.is_none() && !self.privacy && self.switch == 0 {
            self.switch = SHELL;
        }
        core::mem::take(&mut self.switch)
    }
    pub fn take_clear(&mut self) -> bool {
        core::mem::take(&mut self.notify_clear)
    }
    pub fn clear_local(&mut self) {
        self.clear_sessions();
        self.notify_clear = false;
    }
    fn route_app(&mut self, i: usize) -> bool {
        match (self.role, i) {
            (SHELL, NOTES) => self.switch = EDITOR,
            (SHELL, FILES) => self.switch = FILE_VIEW,
            (EDITOR, TERM) => self.switch = SHELL,
            _ => return false,
        }
        true
    }
    fn open(&mut self, i: usize) {
        if self.route_app(i) {
            return;
        }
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
    pub fn set_clock(&mut self, base: Option<u64>, elapsed: u64) {
        self.sync_at = elapsed;
        self.rtc = base;
    }
    pub fn attach_calculator(&mut self, port: CalcPort) {
        if let Some(c) = self.calc.as_mut() {
            c.attach(port);
        }
    }
    fn show_calc(&mut self) {
        self.menu = false;
        self.memory = false;
        self.drag = None;
        self.date_open = false;
        self.calc = Some(Default::default());
        self.dirty = true;
    }
    pub fn enable_reader(&mut self, resolver: &'static str) {
        if !self.spaces[0].note.persistent {
            self.resolver = Some(resolver);
            self.browse()
        }
    }
    pub fn network_status(&mut self, status: &str) {
        // Only fixed diagnostic labels. No addresses, input or page contents.
        if self.net_state != status {
            self.net_state.clear();
            self.net_state.push_str(status);
        }
    }
    pub fn google_doh(&self) -> bool {
        self.resolver == Some(reader::GOOGLE)
    }
    pub fn pending_ids(&self) -> [u32; 4] {
        let mut ids = [0; 4];
        for (dest, tab) in ids.iter_mut().zip(self.browser.iter().chain(&self.tabs)) {
            *dest = tab
                .remote
                .as_ref()
                .and_then(|p| p.serial)
                .unwrap_or_default()
        }
        ids
    }
    pub fn awaiting(&self, id: u32) -> bool {
        id != 0
            && self
                .browser
                .iter()
                .chain(self.tabs.iter())
                .any(|b| b.remote.as_ref().is_some_and(|p| p.serial == Some(id)))
    }
    pub fn take_request(&mut self) -> Option<(u32, String)> {
        self.resolver?;
        let p = self.browser.as_mut()?.remote.as_mut()?;
        if p.serial != Some(0) {
            return None;
        }
        self.request_id = self.request_id.checked_add(1)?;
        p.serial = Some(self.request_id);
        Some((self.request_id, p.url.clone()))
    }
    pub fn receive_page(&mut self, id: u32, data: &str) {
        for (index, b) in self
            .browser
            .iter_mut()
            .chain(self.tabs.iter_mut())
            .enumerate()
        {
            if let Some(page) = b
                .remote
                .as_mut()
                .filter(|p| id != 0 && p.serial == Some(id))
            {
                page.receive(data);
                if index == 0 {
                    self.refresh(gxsink::window(self.w, self.h));
                }
                return;
            }
        }
    }
    fn close_browser(&mut self) {
        self.video = None;
        self.tabs.clear();
        self.browser = None
    }
    fn browse(&mut self) {
        if matches!(self.role, SHELL | EDITOR) {
            self.switch = WEB;
            return;
        }
        self.video = None;
        self.tabs.clear();
        self.browser = Some(gxsink::Browser::new(self.resolver));
        self.menu = false;
        self.memory = false;
        self.drag = None;
        self.dirty = true
    }
    fn toggle_privacy(&mut self) {
        self.close_browser();
        self.reset_armed = false;
        self.privacy = !self.privacy;
        self.cleared = false;
        self.drag = None;
        self.memory = false;
        self.menu = false;
        self.dirty = true;
    }
    fn clear_sessions(&mut self) {
        self.notify_clear = self.role != 0;
        self.lower_valid = false;
        self.lower.fill(0);
        for ws in &mut self.spaces {
            ws.terminal = Terminal::new(false)
        }
        zeroize::Zeroize::zeroize(&mut self.clipboard);
        self.clipboard.shrink_to_fit();
        self.cleared = true;
        self.dirty = true;
    }
    /// The native desktop exits on confirmation so the supervisor can
    /// discard the entire address space. Offline sessions reset in place.
    pub fn confirms_private_reset(&self, k: Key) -> bool {
        self.privacy && self.reset_armed && k == Key::Enter && !self.spaces[0].note.persistent
    }
    pub fn key(&mut self, k: Key) {
        self.key_with_router(k, gxsink::local)
    }
    pub fn key_with_router(&mut self, k: Key, route: impl FnOnce(&str) -> Option<usize>) {
        self.key_with_worker(k, |job| match job {
            Job::Script(_, _) => None,
            Job::Address(s) => route(s).map(|id| id as u64),
            Job::Text(s) => Some(aether_memory::text_tools::scan(s.as_bytes())),
        });
    }
    pub fn key_with_worker(&mut self, k: Key, worker: impl FnOnce(Job<'_>) -> Option<u64>) {
        use Key::*;
        if self.date_open {
            self.date_open = false;
            self.dirty = true;
            if k == Esc {
                return;
            }
        }
        if k == Alt(b'p') {
            self.calc = None;
            self.toggle_privacy();
            return;
        }
        if self.privacy {
            if k == ShiftCtrl(b'x') && !self.spaces[0].note.persistent {
                self.reset_armed = true;
                self.dirty = true;
                return;
            }
            if self.confirms_private_reset(k) {
                self.clear_sessions();
                self.net_state = "Idle".into();
                self.scratch = Default::default();
                self.spaces = core::array::from_fn(|i| Workspace::new(self.w, self.h, i));
                self.space = usize::from(self.w >= 1080);
                self.status = "";
                self.pending_layout = None;
                self.toggle_privacy();
                return;
            }
            self.reset_armed = false;
            self.dirty = true;
            match k {
                Esc => self.toggle_privacy(),
                ShiftCtrl(b'k') => self.clear_sessions(),
                _ => (),
            }
            return;
        }
        if self.role == WEB && matches!(k, Alt(b't' | b'n' | b'f')) {
            if self.video.is_some() || self.pending_ids() != [0; 4] {
                self.close_browser()
            }
            self.switch = match k {
                Alt(b'n') => EDITOR,
                Alt(b'f') => FILE_VIEW,
                _ => SHELL,
            };
            return;
        }
        if self.video_key(k) {
            return;
        }
        if let Some(browser) = self.browser.as_mut() {
            // Switch only on an idle, single start tab. Recreate its state
            // so a previous response cannot acquire the new provider label.
            if k == Ctrl(b'd')
                && self.resolver.is_some_and(reader::native)
                && self.tabs.is_empty()
                && browser.can_switch_dns()
            {
                self.resolver = Some(if self.google_doh() {
                    reader::NATIVE
                } else {
                    reader::GOOGLE
                });
                self.browse();
                return;
            }
            if self.resolver.is_some() && matches!(k, Ctrl(b't' | b'w' | b'\t')) {
                match k {
                    Ctrl(b't') if self.tabs.len() < 3 => {
                        self.tabs.push(core::mem::replace(
                            browser,
                            gxsink::Browser::new(self.resolver),
                        ));
                    }
                    Ctrl(b'\t') if !self.tabs.is_empty() => {
                        core::mem::swap(browser, &mut self.tabs[0]);
                        self.tabs.rotate_left(1);
                    }
                    Ctrl(b'w') => self.browser = self.tabs.pop(),
                    _ => (),
                }
                self.refresh(gxsink::window(self.w, self.h).inset(-19));
                return;
            }
            let damage = browser.damage(self.w, self.h, k);
            if k == Enter && browser.script_pending() {
                browser.run_script(worker);
                self.refresh(gxsink::window(self.w, self.h).inset(-19));
                return;
            }
            if !browser.key_with_router(k, |url| {
                worker(Job::Address(url)).and_then(|n| usize::try_from(n).ok())
            }) {
                self.close_browser()
            }
            self.refresh(damage);
            return;
        }
        if let Some(calc) = self.calc.as_mut() {
            if !calc.input(k) {
                self.calc = None;
                self.dirty = true
            } else {
                self.refresh(tools::Calculator::bounds(self.w, self.h))
            }
            return;
        }
        if k == Alt(b'c') || (self.menu && k == Text(b'6')) {
            self.show_calc();
            return;
        }
        if k == Alt(b'g') || (self.menu && k == Text(b'5')) {
            self.browse();
            return;
        }
        let active = self.spaces[self.space].active();
        let prompt = &self.spaces[self.space].terminal.pane().line;
        let terminal_only = active == Some(TERM)
            && ((k == Tab && !prompt.is_empty())
                || (k == Enter
                    && !matches!(
                        prompt.trim(),
                        "notes" | "files" | "settings" | "study" | "build" | "focus" | "gxsink"
                    )));
        let local = !self.menu
            && !self.memory
            && (terminal_only || !matches!(k, Alt(_) | Close | Menu | Tab | Enter))
            && matches!(active, Some(NOTES | TERM));
        if local {
            let s = &self.spaces[self.space];
            let r = s.win[active.unwrap()].r;
            let n = &s.note;
            let damaged = if active == Some(TERM) {
                let t = &s.terminal;
                // A successful listing/clear changes just the active pane when
                // no error, scrollback or transient tip needs clearing.
                if k == Enter
                    && !t.pane().error
                    && t.tip.is_empty()
                    && t.pane().scroll == 0
                    && matches!(
                        prompt.trim(),
                        "ls" | "dir"
                            | "clear"
                            | "help"
                            | "uname"
                            | "pwd"
                            | "fetch"
                            | "mem"
                            | "uptime"
                            | "privacy"
                            | "ls /tmp"
                            | "dir /tmp"
                            | "ls /system"
                            | "ls /"
                    )
                {
                    Some(t.bounds(r, t.selected()))
                } else {
                    t.prompt_damage(k)
                }
            } else if let Text(ch) = k {
                // When appending within a single, already unsaved line no
                // content below it changes. Wraps and status changes fall back.
                let fits = !n.text.is_empty()
                    && n.text.len() < 8191
                    && !n.select
                    && n.top == 0
                    && n.pos == n.text.len()
                    && n.saved.is_none()
                    && !n.text.contains('\n')
                    && width(BODY, &n.text) + advance(BODY, ch) < r.w - 52;
                fits.then_some(rect(r.x + 20, r.y + 103, r.w - 40, 34))
            } else {
                None
            };
            self.refresh(damaged.unwrap_or(rect(r.x, r.y + TITLEBAR, r.w, r.h - TITLEBAR)));
            if (active == Some(NOTES) || k == Enter)
                && self.spaces[self.space].order.contains(&FILES)
            {
                self.refresh(self.spaces[self.space].win[FILES].r)
            }
        } else {
            self.dirty = true
        }
        self.drag = None;
        if k == ShiftCtrl(b's') {
            self.open(SETTINGS);
            self.request_layout(false);
            self.dirty = true;
            return;
        }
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
                if k == Alt(b'\t')
                    || k == Tab && !(s.active() == Some(TERM) && !s.terminal.pane().line.is_empty())
                {
                    if let Some(a) = s.order.iter().copied().find(|&a| !s.win[a].hidden) {
                        s.open(a)
                    }
                    return;
                }
                let Some(a) = s.active() else { return };
                if matches!(k, Close | Alt(b'w')) {
                    if a == TERM {
                        s.terminal = Terminal::new(false);
                        zeroize::Zeroize::zeroize(&mut self.clipboard);
                        self.clipboard.shrink_to_fit()
                    }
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
                    TERM => {
                        if k == Enter {
                            self.command(|text| worker(Job::Text(text)))
                        } else {
                            s.terminal.change(k, &mut self.clipboard)
                        }
                    }
                    FILES => {
                        if let Some(i) =
                            s.explorer
                                .key(k, s.win[FILES].r, self.home.as_ref(), &self.scratch)
                        {
                            self.workspace(i);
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
        if self.video.is_some() {
            if press & 1 != 0 {
                self.video_click();
            }
            return;
        }
        if self.role == WEB && !self.privacy && press & 1 != 0 && self.x < DOCK {
            for (app, to) in [(NOTES, EDITOR), (TERM, SHELL), (FILES, FILE_VIEW)] {
                if dock(app, self.h).contains(self.x, self.y) {
                    if self.pending_ids() != [0; 4] {
                        self.close_browser()
                    }
                    self.switch = to;
                    return;
                }
            }
        }
        if let Some(browser) = self.browser.as_mut() {
            if press & 1 != 0 {
                if !browser.click(self.w, self.h, self.x, self.y) {
                    self.close_browser()
                }
                self.refresh(gxsink::window(self.w, self.h).inset(-19));
            }
            return;
        }
        if self.privacy && press != 0 {
            self.reset_armed = false;
            self.dirty = true;
            if press & 1 != 0 && clear_button(self.w).contains(self.x, self.y) {
                self.clear_sessions()
            } else {
                self.toggle_privacy()
            }
            return;
        }
        if let Some(calc) = self.calc.as_mut() {
            if press & 1 != 0 {
                let r = tools::Calculator::bounds(self.w, self.h);
                if !calc.click(r, self.x, self.y) {
                    self.calc = None;
                    self.dirty = true
                } else {
                    self.refresh(r)
                }
            }
            return;
        }
        if press != 0 {
            if press & 1 != 0 && self.y < TOP && self.x >= self.w - 110 {
                self.date_open = !self.date_open;
                self.menu = false;
                self.memory = false;
                self.dirty = true;
                return;
            }
            if self.date_open {
                self.date_open = false;
                self.dirty = true;
                return;
            }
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
            let old = *r;
            if d.resize {
                r.w = (self.x - d.dx).clamp(324, self.w - r.x - 6);
                r.h = (self.y - d.dy).clamp(270, self.h - r.y - 6);
            } else {
                r.x = self.x - d.dx;
                r.y = self.y - d.dy
            }
            *r = fit(*r, self.w, self.h);
            let new = *r;
            if old == new {
                return;
            }
            let cached = if self.dirty
                || d.resize
                || !matches!(d.app, TERM | NOTES)
                || self.menu
                || self.memory
                || self.spaces[self.space].active() != Some(d.app)
            {
                None
            } else if self.area.is_none() {
                Some(old)
            } else {
                self.moved
                    .filter(|(_, prev)| *prev == old)
                    .map(|(start, _)| start)
            };
            self.refresh(old.union(new).inset(-19));
            self.moved = cached.map(|source| (source, new));
        }
    }
    fn click(&mut self) {
        let (x, y) = (self.x, self.y);
        if self.menu && menu_item(5).contains(x, y) {
            self.show_calc();
            return;
        }
        if (self.w >= 1040 && gxsink::button(self.w).contains(x, y))
            || (self.menu && menu_item(4).contains(x, y))
        {
            self.browse();
            return;
        }
        if y < TOP {
            if self.w >= 1040 && privacy_button(self.w).contains(x, y) {
                self.toggle_privacy();
                return;
            }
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
            if (dock_y(self.h) + 201..dock_y(self.h) + 246).contains(&y) {
                self.memory = !self.memory;
                self.menu = false;
                return;
            }
            self.memory = false;
            let dy = dock_y(self.h);
            if (dy..dy + 62).contains(&y) {
                self.menu = !self.menu;
                return;
            }
            self.menu = false;
            for a in 0..4 {
                if dock(a, self.h).contains(x, y) {
                    if self.route_app(a) {
                        return;
                    }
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
                if a == TERM {
                    s.terminal = Terminal::new(false);
                    zeroize::Zeroize::zeroize(&mut self.clipboard);
                    self.clipboard.shrink_to_fit()
                }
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
            TERM => s.terminal.click(r, x, y),
            NOTES => {
                if dy >= r.h - 44 {
                    if dx >= r.w - 104 {
                        s.note.checkpoint()
                    } else if dx >= r.w - 200 {
                        s.note.revert()
                    }
                } else if self.space == 1
                    && (22..55).contains(&dx)
                    && (106..214).contains(&dy)
                    && s.note.shows_tasks()
                    && s.note.top == 0
                    && r.h >= 300
                {
                    s.note.checklist(((dy - 106) / 36) as usize)
                } else if dy >= 106 {
                    s.note.click(r.w - 52, dx - 26, ((dy - 106) / 24) as usize)
                }
            }
            FILES => {
                if let Some(k) = s.explorer.click(r, x, y) {
                    if let Some(i) = s.explorer.key(k, r, self.home.as_ref(), &self.scratch) {
                        self.workspace(i);
                        self.open(NOTES);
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
fn privacy_button(w: i32) -> Rect {
    rect(w - 435, 7, 120, 36)
}
fn clear_button(w: i32) -> Rect {
    rect(w - 394, TOP + 237, 350, 38)
}
fn memory_btn(w: i32) -> Rect {
    rect(w - 226, 8, 104, 34)
}
fn dock_y(h: i32) -> i32 {
    TOP + (h - TOP - 313) / 2
}
fn dock(a: usize, h: i32) -> Rect {
    rect(14, dock_y(h) + [112, 67, 157, 255][a], 44, 44)
}
fn menu_item(a: usize) -> Rect {
    rect(94, 114 + a as i32 * 45, 252, 41)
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
