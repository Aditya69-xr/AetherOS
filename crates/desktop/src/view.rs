use super::*;

pub(super) fn clock(c: &mut Canvas, base: Option<u64>, t: u64) {
    c.fill(rect(c.w - 85, 14, 85, 24), BAR);
    c.text(c.w - 82, 16, &tools::now(base, t).0, BOLD, TEXT);
}
impl Desktop {
    // Reuse an unchanged topmost opaque surface. The cursor lives only in
    // scanout. Traverse bottom-up for downward moves to protect unread rows.
    pub(super) fn move_surface(&mut self, area: Rect, from: Rect, to: Rect) {
        // Compare before overwriting each destination. The copy order keeps
        // every source row intact even for overlapping diagonal movements.
        let mid = from.intersect(to).inset(16);
        if mid.w >= 128 && mid.h > 0 {
            self.overlap = mid;
        }
        for i in 0..from.h {
            let row = if to.y > from.y { from.h - 1 - i } else { i };
            let src = ((from.y + row) * self.w + from.x) as usize;
            let dst = ((to.y + row) * self.w + to.x) as usize;
            let y = to.y + row;
            let data = &mut self.canvas.data;
            if self.overlap.w > 0 && y >= mid.y && y < mid.y + mid.h {
                let x = (mid.x - to.x) as usize;
                let end = x + mid.w as usize;
                let same = data[src + x..src + end] == data[dst + x..dst + end];
                self.unchanged[y as usize] = same;
                if same {
                    // Skip equal pixels in RAM as well as on scanout.
                    // Preserve unread pixels on long horizontal moves.
                    let left = (src..src + x, dst);
                    let right = (src + end..src + from.w as usize, dst + end);
                    let spans = if dst > src {
                        [right, left]
                    } else {
                        [left, right]
                    };
                    for (range, target) in spans {
                        data.copy_within(range, target);
                    }
                    continue;
                }
            }
            data.copy_within(src..src + from.w as usize, dst);
        }
        self.translating = self.lower_valid;
        for r in [
            rect(area.x, area.y, area.w, to.y - area.y),
            rect(area.x, to.y + to.h, area.w, area.y + area.h - to.y - to.h),
            rect(area.x, to.y, to.x - area.x, to.h),
            rect(to.x + to.w, to.y, area.x + area.w - to.x - to.w, to.h),
        ] {
            if r.w > 0 && r.h > 0 {
                self.paint(r)
            }
        }
        self.translating = false;
    }
    pub(super) fn paint(&mut self, damage: Rect) {
        let (w, h) = (self.w, self.h);
        let c = &mut self.canvas;
        c.clip = damage;
        // An opaque, topmost document owns these pixels. Skip wallpaper,
        // shadows, inactive windows and window borders on the input path.
        if let Some(browser) = &self.browser {
            let b = gxsink::window(w, h);
            if damage.intersect(b.inset(10)) == damage {
                if let Some(movie) = &self.video {
                    movie.draw(c)
                } else {
                    browser.draw(c, self.tabs.len() + 1)
                };
                c.reset();
                return;
            }
        }
        if self.calc.is_none()
            && !self.date_open
            && !self.menu
            && !self.privacy
            && !self.memory
            && self.browser.is_none()
        {
            let s = &mut self.spaces[self.space];
            if let Some(a @ (TERM | NOTES)) = s.active() {
                let r = s.win[a].r;
                let body = rect(r.x + 2, r.y + TITLEBAR, r.w - 4, r.h - TITLEBAR - 22);
                if damage.intersect(body) == damage {
                    c.fill(damage, if a == TERM { INK } else { PANEL });
                    if a == TERM {
                        super::terminal::draw(c, r, &s.terminal, true, !s.note.persistent)
                    } else {
                        note(c, r, &mut s.note, self.space, true)
                    }
                    c.reset();
                    return;
                }
            }
        }
        if damage.w == w && damage.h == h {
            c.data.copy_from_slice(&self.background)
        } else {
            for y in damage.y..damage.y + damage.h {
                let i = (y * w + damage.x) as usize;
                let range = i..i + damage.w as usize;
                let src = if self.translating && y >= TOP {
                    &self.lower
                } else {
                    &self.background
                };
                c.data[range.clone()].copy_from_slice(&src[range]);
            }
        }
        if damage.y < TOP {
            c.fill(rect(0, 0, w, TOP), BAR);
            c.fill(rect(0, TOP - 1, w, 1), EDGE);
            if w >= 800 {
                c.mark(21, 14, 1);
                c.text(56, 16, "A E T H E R", BOLD, TEXT);
            } else {
                c.mark(22, 14, 1)
            }
            for (i, s) in SPACES.iter().enumerate() {
                let r = tab(w, i);
                if i == self.space {
                    c.round(r, 9, 0x263646);
                    c.center(r, s, BOLD, MINT)
                } else {
                    c.center(r, s, BOLD, DIM)
                }
            }
            if w >= 1040 {
                let b = gxsink::button(w);
                c.round(b, 10, 0x1d2934);
                c.dot(b.x + 18, 25, 8, BLUE);
                c.dot(b.x + 18, 25, 5, 0x1d2934);
                c.text(b.x + 34, 16, "Gxsink", BOLD, TEXT);
                if self.privacy {
                    c.round(privacy_button(w), 9, EDGE)
                }
                let x = w - 425;
                c.line(x, 19, x + 9, 15, 2, MINT);
                c.line(x + 9, 15, x + 18, 19, 2, MINT);
                c.line(x, 19, x + 2, 29, 2, MINT);
                c.line(x + 18, 19, x + 16, 29, 2, MINT);
                c.line(x + 2, 29, x + 9, 35, 2, MINT);
                c.line(x + 16, 29, x + 9, 35, 2, MINT);
                c.text(
                    x + 30,
                    15,
                    if self.spaces[0].note.persistent {
                        "Offline"
                    } else if self.resolver.is_some_and(reader::native) {
                        "Native"
                    } else if self.resolver.is_some() {
                        "Reader"
                    } else {
                        "RAM only"
                    },
                    BODY,
                    TEXT,
                );
            }
            let r = tile_btn(w);
            c.round(rect(r.x + 4, 17, 20, 16), 3, DIM);
            c.fill(rect(r.x + 6, 19, 7, 12), BAR);
            c.fill(rect(r.x + 15, 19, 7, 12), BAR);
            c.text(r.x + 32, 16, "Tile", BOLD, DIM);
            let r = memory_btn(w);
            if self.memory {
                c.round(r, 8, EDGE)
            }
            for i in 0..3 {
                c.fill(rect(r.x + 8 + i * 6, 28 - i * 4, 3, 5 + i * 4), MINT)
            }
            c.text(r.x + 34, 16, "Memory", BOLD, TEXT);
            c.fill(rect(w - 114, 15, 1, 20), EDGE);
            c.dot(w - 95, 25, 4, MINT);
            clock(c, self.rtc, self.stats.seconds.saturating_sub(self.sync_at));
        }
        if !self.translating && damage.x < DOCK + 16 {
            let dy = dock_y(h);
            let panel = rect(9, dy, 54, 313);
            c.round(panel, 15, 0x38404b);
            c.round(panel.inset(1), 14, BAR);
            if self.menu {
                c.round(rect(14, dy + 8, 44, 44), 11, EDGE)
            }
            for i in 0..4 {
                let x = 25 + (i % 2) * 13;
                let y = dy + 19 + (i / 2) * 13;
                c.round(rect(x, y, 9, 9), 2, TEXT);
                c.round(rect(x + 2, y + 2, 5, 5), 1, BAR);
            }
            c.fill(rect(19, dy + 61, 34, 1), EDGE);
            let info = rect(14, dy + 202, 44, 44);
            if self.memory {
                c.round(info, 10, EDGE)
            }
            for i in 0..3 {
                c.round(rect(25 + i * 8, dy + 221 - i * 5, 5, 7 + i * 5), 2, MINT)
            }
            c.fill(rect(19, dy + 247, 34, 1), EDGE);
            let s = &self.spaces[self.space];
            let active = s.active();
            for a in 0..4 {
                let r = dock(a, h);
                if active == Some(a) {
                    c.round(r, 12, 0x243442)
                }
                if s.order.contains(&a) {
                    let n = if active == Some(a) { 20 } else { 6 };
                    c.round(rect(10, r.y + 22 - n / 2, 3, n), 1, MINT)
                }
                icon(c, a, r.x + 8, r.y + 8);
            }
        }
        let lengths = self.spaces.each_ref().map(|v| v.note.text.len());
        let s = &mut self.spaces[self.space];
        let active = s.active();
        if active.is_none() {
            let r = rect((w - 384) / 2 + DOCK / 2, h / 2 - 30, 384, 90);
            c.round(r, 14, BAR);
            c.center(rect(r.x, r.y + 8, 384, 34), "Open an app", HEAD, TEXT);
            c.center(
                rect(r.x, r.y + 43, 384, 30),
                "Press F1 or click the grid in the dock",
                BODY,
                MINT,
            );
        }
        for j in 0..s.order.len() {
            let a = s.order[j];
            let win = s.win[a];
            if win.hidden {
                continue;
            }
            let focused = Some(a) == active;
            if self.translating && !focused {
                continue;
            }
            // Snapshot the complete stack beneath the moving client only on
            // title press. Each move restores newly exposed pixels directly.
            if focused
                && damage == rect(0, 0, w, h)
                && self.drag.is_some_and(|drag| drag.app == a && !drag.resize)
                && !self.menu
                && !self.memory
            {
                self.lower.copy_from_slice(&c.data);
                self.lower_valid = true;
            }
            let r = win.r;
            let hit = r.inset(-19).intersect(damage);
            if hit.w == 0 || hit.h == 0 {
                continue;
            }
            shell(c, r, a, focused, win.restore.is_some());
            c.clip = rect(r.x + 2, r.y + TITLEBAR, r.w - 4, r.h - TITLEBAR - 2).intersect(damage);
            match a {
                NOTES => note(c, r, &mut s.note, self.space, focused),
                TERM => super::terminal::draw(c, r, &s.terminal, focused, !s.note.persistent),
                FILES => s
                    .explorer
                    .draw(c, r, &lengths, self.home.as_ref(), &self.scratch),
                SETTINGS => settings(c, r, self.theme, self.speed, self.status),
                _ => (),
            }
            c.clip = damage;
            if win.restore.is_none() {
                for n in [4, 9] {
                    c.line(
                        r.x + r.w - 7 - n,
                        r.y + r.h - 7,
                        r.x + r.w - 7,
                        r.y + r.h - 7 - n,
                        1,
                        DIM,
                    )
                }
            }
        }
        if self.menu {
            launcher(c)
        }
        if self.memory {
            budget(c, self.stats)
        }
        if self.privacy {
            let panel = rect(w - 420, TOP + 10, 402, 320);
            c.shadow(panel);
            c.round(panel, 14, EDGE);
            c.round(panel.inset(1), 13, BAR);
            let x = panel.x + 26;
            let y = panel.y + 19;
            let disk = self.spaces[0].note.persistent;
            c.text(x, y, "Session privacy", WINDOW, TEXT);
            c.text(
                x,
                y + 42,
                if disk {
                    "Local storage   /   Unencrypted"
                } else {
                    "RAM only   /   No persistent notes"
                },
                HEAD,
                if disk { GOLD } else { MINT },
            );
            for (i, line) in (if disk {
                [
                    "Notes, home files and layout can persist.",
                    "Use Run-Private.cmd for a temporary session.",
                ]
            } else {
                [
                    if self.resolver == Some(LAB) {
                        "Local TCP lab. Test traffic is recorded."
                    } else if self.resolver.is_some_and(reader::native) {
                        "Native HTTPS. Sites see your public IP."
                    } else if self.resolver.is_some() {
                        "HTTPS reader via Windows. Sites see your IP."
                    } else {
                        "Closing the VM discards these notes."
                    },
                    "Save keeps a copy only until you close the VM.",
                ]
            })
            .iter()
            .enumerate()
            {
                c.text(x, y + 73 + i as i32 * 21, line, BOLD, DIM);
            }
            c.fill(rect(x, y + 132, 350, 1), EDGE);
            c.text(
                x,
                y + 149,
                "Clear all terminal tabs, command history",
                BODY,
                TEXT,
            );
            c.text(x, y + 172, "and clipboard. Notes stay open.", BODY, TEXT);
            let clear = clear_button(w);
            c.round(clear, 8, if self.cleared { EDGE } else { MINT });
            c.center(
                clear,
                if self.cleared {
                    "Cleared across all workspaces"
                } else {
                    "Clear terminals and clipboard"
                },
                BOLD,
                if self.cleared { MINT } else { BAR },
            );
            c.text(
                x,
                y + 263,
                if self.reset_armed {
                    "Enter discards all RAM files and notes. Esc cancels."
                } else if !disk {
                    "Ctrl+Shift+X   Reset private session    Esc   Close"
                } else {
                    "Ctrl + Shift + K    Clear all       Esc    Close"
                },
                SMALL,
                DIM,
            );
        }
        if self.date_open {
            let p = rect(w - 248, TOP + 8, 232, 98);
            c.shadow(p);
            c.round(p, 8, EDGE);
            c.round(p.inset(1), 7, BAR);
            c.text(p.x + 18, p.y + 14, "Local date", BOLD, DIM);
            c.text(
                p.x + 18,
                p.y + 44,
                &tools::now(self.rtc, self.stats.seconds.saturating_sub(self.sync_at)).1,
                TITLE,
                TEXT,
            );
        }
        if let Some(calc) = &self.calc {
            calc.draw(c)
        }
        if let Some(browser) = &self.browser {
            if let Some(movie) = &self.video {
                movie.draw(c)
            } else {
                browser.draw(c, self.tabs.len() + 1)
            }
        }
        c.reset();
    }
}

fn icon(c: &mut Canvas, a: usize, x: i32, y: i32) {
    match a {
        NOTES => {
            c.round(rect(x + 2, y, 24, 28), 5, BLUE);
            c.round(rect(x + 4, y + 6, 20, 20), 3, 0xe7f6ff);
            for i in 0..3 {
                c.fill(rect(x + 8, y + 10 + i * 5, 12 - i * 2, 2), 0x3773a8)
            }
            for i in 0..2 {
                c.round(rect(x + 8 + i * 10, y - 1, 2, 5), 1, 0xe7f6ff)
            }
        }
        TERM => {
            c.round(rect(x, y + 2, 28, 24), 6, 0x86a1b6);
            c.round(rect(x + 1, y + 3, 26, 22), 5, 0x1a2c42);
            c.line(x + 5, y + 9, x + 10, y + 14, 2, TEXT);
            c.line(x + 10, y + 14, x + 5, y + 19, 2, TEXT);
            c.fill(rect(x + 14, y + 18, 8, 2), MINT);
        }
        FILES => {
            c.round(rect(x, y + 3, 13, 13), 3, GOLD);
            c.round(rect(x, y + 6, 28, 19), 4, 0x9b8a6c);
            c.fill(rect(x + 2, y + 8, 24, 10), 0xffedc6);
            c.round(rect(x, y + 11, 28, 15), 4, 0xd7be93);
        }
        _ => {
            for (dx, dy) in [
                (0, 11),
                (8, 8),
                (11, 0),
                (8, -8),
                (0, -11),
                (-8, -8),
                (-11, 0),
                (-8, 8),
            ] {
                c.dot(x + 14 + dx, y + 14 + dy, 3, 0xaac2d9)
            }
            c.dot(x + 14, y + 14, 12, 0xaac2d9);
            c.dot(x + 14, y + 14, 7, 0x203344);
            c.dot(x + 14, y + 14, 4, BLUE);
        }
    }
}
fn shell(c: &mut Canvas, r: Rect, a: usize, active: bool, restore: bool) {
    let (x, y, end) = (r.x, r.y, r.x + r.w);
    c.shadow(r);
    c.round(r, 7, if active { 0x545f6a } else { 0x323942 });
    c.round(r.inset(1), 6, if a == TERM { INK } else { PANEL });
    let head = if active { 0x20242a } else { 0x191d22 };
    c.round(rect(x + 1, y + 1, r.w - 2, 40), 6, head);
    c.fill(rect(x + 1, y + 24, r.w - 2, 20), head);
    c.fill(rect(x + 1, y + 43, r.w - 2, 1), EDGE);
    if a == TERM {
        c.text(x + 17, y + 8, ">_", MONO, TEXT);
    } else {
        c.round(rect(x + 18, y + 13, 15, 18), 3, [GOLD, MINT, BLUE, DIM][a]);
        c.fill(rect(x + 20, y + 15, 11, 14), head);
        c.fill(rect(x + 23, y + 19, 6, 1), GOLD);
        c.fill(rect(x + 23, y + 23, 6, 1), GOLD);
    }
    c.text(x + 50, y + 8, APPS[a], WINDOW, TEXT);
    c.fill(rect(end - 111, y + 26, 12, 2), DIM);
    let bx = end - 69;
    if restore {
        c.round(rect(bx + 3, y + 14, 12, 11), 2, DIM);
        c.fill(rect(bx + 4, y + 15, 10, 9), head)
    }
    c.round(rect(bx, y + 17, 12, 11), 2, DIM);
    c.fill(rect(bx + 1, y + 18, 10, 9), head);
    c.line(end - 27, y + 17, end - 17, y + 27, 1, TEXT);
    c.line(end - 27, y + 27, end - 17, y + 17, 1, TEXT);
}

fn note(c: &mut Canvas, r: Rect, e: &mut Editor, space: usize, active: bool) {
    let (x, y, b) = (r.x + 26, r.y, r.y + r.h);
    c.text(
        x,
        y + 60,
        ["Study notes", "Build notes", "Focus notes"][space],
        TITLE,
        TEXT,
    );
    let area = r.w - 52;
    let checklist = space == 1 && r.h >= 300 && e.shows_tasks();
    if checklist {
        e.top = 0;
        for (i, default) in ["Review layout", "Tune frame pacing", "Test shortcuts"]
            .iter()
            .enumerate()
        {
            let item = e.text.lines().nth(i);
            let done = item.is_some_and(|s| s.starts_with("[x] "));
            let yy = y + 108 + i as i32 * 36;
            c.round(rect(x, yy + 4, 18, 18), 4, if done { MINT } else { DIM });
            if done {
                c.line(x + 4, yy + 13, x + 8, yy + 17, 2, BAR);
                c.line(x + 8, yy + 17, x + 14, yy + 9, 2, BAR)
            } else {
                c.round(rect(x + 2, yy + 6, 14, 14), 2, PANEL)
            }
            c.text(
                x + 33,
                yy,
                item.map(|s| &s[4..]).unwrap_or(default),
                LABEL,
                if done { DIM } else { TEXT },
            );
        }
        if r.h >= 345 {
            c.text(
                x,
                y + 242,
                if e.text.is_empty() {
                    "Click a task or type a new note"
                } else {
                    "Ctrl + A to replace the list"
                },
                SMALL,
                DIM,
            );
        }
    } else {
        let lines = e.rows(area);
        let current = e.current(&lines);
        let count = ((r.h - 155) / 24).max(1) as usize;
        e.top = e.top.min(current).max((current + 1).saturating_sub(count));
        if e.text.is_empty() {
            c.text(x + 4, y + 108, "Start typing here...", BODY, DIM);
            if r.h >= 355 && r.w >= 420 {
                c.fill(rect(x, y + 167, area, 1), EDGE);
                c.text(x, y + 188, "QUICK KEYS", SMALL, MINT);
                for (i, (key, label)) in [
                    ("Alt + 1 / 2 / 3", "Switch workspace"),
                    ("Alt + T", "Open terminal"),
                    ("F1", "Show apps and shortcuts"),
                ]
                .iter()
                .enumerate()
                {
                    let top = y + 219 + 32 * i as i32;
                    c.round(rect(x, top, 107, 25), 6, 0x203b46);
                    c.center(rect(x, top, 107, 25), key, SMALL, TEXT);
                    c.text(x + 122, top + 3, label, BOLD, DIM);
                }
            }
        }
        for (i, &(a, z)) in lines.iter().enumerate().skip(e.top).take(count) {
            let yy = y + 108 + (i - e.top) as i32 * 24;
            let row = &e.text[a..z];
            if e.select {
                c.fill(rect(x, yy, width(BODY, row), 23), 0x235e6a)
            }
            c.text(x, yy, row, BODY, TEXT);
            if i == current && active && !e.select {
                c.fill(rect(x + width(BODY, &e.text[a..e.pos]), yy, 2, 21), MINT)
            }
        }
    }
    c.fill(rect(r.x + 1, b - 45, r.w - 2, 1), EDGE);
    let info = if e.failed {
        "Save failed"
    } else if e.saved.as_ref() == Some(&e.text) {
        if e.persistent {
            "Saved to disk"
        } else {
            "Saved in RAM"
        }
    } else if e.text.len() == 8192 {
        "Full, unsaved"
    } else if !e.persistent {
        "RAM only"
    } else if e.text.is_empty() && e.saved.is_none() {
        "Local note"
    } else {
        "Unsaved"
    };
    c.text(x, b - 31, info, SMALL, DIM);
    if e.saved.is_some() {
        c.text(r.x + r.w - 172, b - 32, "Restore", BOLD, DIM);
    }
    let save = rect(r.x + r.w - 101, b - 37, 78, 29);
    c.round(save, 7, MINT);
    c.center(save, "Save", BOLD, BAR)
}

fn settings(c: &mut Canvas, r: Rect, theme: usize, speed: i32, status: &str) {
    c.text(r.x + 22, r.y + 53, "Wallpaper", HEAD, TEXT);
    for (i, name) in ["Graphite", "Dusk", "Slate"].iter().enumerate() {
        let b = theme_row(r, i);
        c.round(b, 9, if i == theme { MINT } else { EDGE });
        c.round(b.inset(2), 7, [0x303842, 0x594572, 0x354c65][i]);
        c.center(b, name, BOLD, TEXT);
    }
    let b = speed_btn(r);
    c.text(r.x + 22, b.y + 5, "Pointer speed", BODY, TEXT);
    c.round(b, 7, EDGE);
    c.center(b, if speed == 1 { "1x" } else { "2x" }, BOLD, MINT);
    for (reset, label) in [(false, "Save layout"), (true, "Reset layout")] {
        let b = layout_button(r, reset);
        c.round(b, 7, if reset { EDGE } else { MINT });
        c.center(b, label, BOLD, if reset { TEXT } else { BAR });
    }
    let line = if status.is_empty() {
        "Apply on next boot"
    } else {
        status
    };
    c.text(r.x + 22, r.y + 246, line, SMALL, MINT);
    if r.h >= 325 {
        c.text(
            r.x + 22,
            r.y + 281,
            "Saves windows, wallpaper and speed.",
            SMALL,
            DIM,
        );
        c.text(
            r.x + 22,
            r.y + 302,
            "Save each note separately with Ctrl + S.",
            SMALL,
            DIM,
        );
    }
}
fn launcher(c: &mut Canvas) {
    let panel = rect(80, 64, 280, 322);
    c.shadow(panel);
    c.round(panel, 14, EDGE);
    c.round(panel.inset(1), 13, BAR);
    c.text(102, 82, "Applications", HEAD, TEXT);
    for (i, app) in APPS.iter().enumerate() {
        let b = menu_item(i);
        c.round(b, 8, PANEL);
        icon(c, i, b.x + 10, b.y + 8);
        c.text(b.x + 49, b.y + 12, app, BODY, TEXT);
        c.text(
            b.x + 185,
            b.y + 14,
            ["Alt + N", "Alt + T", "Alt + F", "Alt + S"][i],
            SMALL,
            DIM,
        );
    }
    let b = menu_item(4);
    c.round(b, 8, PANEL);
    c.dot(b.x + 23, b.y + 22, 11, BLUE);
    c.dot(b.x + 23, b.y + 22, 7, PANEL);
    c.text(b.x + 49, b.y + 12, "Gxsink", BODY, TEXT);
    c.text(b.x + 185, b.y + 14, "Alt + G", SMALL, DIM);
    let b = menu_item(5);
    c.round(b, 6, PANEL);
    c.text(b.x + 16, b.y + 8, "=", HEAD, MINT);
    c.text(b.x + 49, b.y + 10, "Calculator", BODY, TEXT);
    c.text(b.x + 185, b.y + 12, "Alt + C", SMALL, DIM);
}
fn budget(c: &mut Canvas, stats: Stats) {
    let x = c.w - 320;
    let b = rect(x, TOP + 10, 308, 319);
    c.shadow(b);
    c.round(b, 13, EDGE);
    c.round(b.inset(1), 12, BAR);
    let x = x + 22;
    let y = b.y + 22;
    c.text(x, y, "MEMORY   /   OVERVIEW", SMALL, MINT);
    c.text(x, y + 28, &format!("{} MiB", stats.free >> 20), LARGE, TEXT);
    c.text(x, y + 78, "Available memory", BODY, DIM);
    c.round(rect(x, y + 119, 264, 8), 4, EDGE);
    let free = (264 * stats.free / stats.usable.max(1)) as i32;
    c.round(rect(x, y + 119, free, 8), 4, MINT);
    for (i, (label, val)) in [
        ("Usable at boot", stats.usable),
        ("App memory limit", stats.heap),
        ("App memory used", stats.used),
    ]
    .iter()
    .enumerate()
    {
        let yy = y + 151 + i as i32 * 33;
        c.text(x, yy, label, BODY, TEXT);
        c.text(x + 182, yy, &format!("{} KiB", val >> 10), SMALL, DIM);
    }
    c.text(x, y + 266, "Click or press Esc to dismiss", SMALL, MINT);
}
