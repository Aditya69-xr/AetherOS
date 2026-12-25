use super::*;

pub(super) fn uptime(c: &mut Canvas, t: u64) {
    c.fill(rect(c.w - 85, 14, 85, 24), BAR);
    c.text(
        c.w - 82,
        16,
        &format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60),
        BOLD,
        TEXT,
    );
}
impl Desktop {
    pub(super) fn paint(&mut self) {
        let (w, h) = (self.w, self.h);
        let c = &mut self.canvas;
        c.data.copy_from_slice(&self.background);
        c.fill(rect(0, 0, w, TOP), BAR);
        c.fill(rect(0, TOP - 1, w, 1), EDGE);
        c.fill(rect(0, TOP, DOCK, h - TOP), BAR);
        c.fill(rect(DOCK - 1, TOP, 1, h - TOP), EDGE);
        if w >= 800 {
            c.mark(21, 14, 1);
            c.text(56, 16, "A E T H E R", BOLD, TEXT);
        } else {
            c.mark(22, 14, 1)
        }
        for (i, s) in SPACES.iter().enumerate() {
            let r = tab(w, i);
            if i == self.space {
                c.round(r, 9, 0x20413f);
                c.center(r, s, BOLD, MINT)
            } else {
                c.center(r, s, BOLD, DIM)
            }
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
        uptime(c, self.stats.seconds);

        if self.menu {
            c.round(rect(10, 61, 48, 48), 11, EDGE)
        }
        for i in 0..4 {
            c.round(
                rect(23 + (i % 2) * 13, 74 + (i / 2) * 13, 9, 9),
                2,
                if i == 1 { MINT } else { TEXT },
            )
        }
        c.fill(rect(15, 118, 38, 1), EDGE);
        let lengths = self.spaces.each_ref().map(|v| v.note.text.len());
        let s = &mut self.spaces[self.space];
        let active = s.active();
        for a in 0..4 {
            let r = dock(a);
            if active == Some(a) {
                c.round(r, 12, 0x203643)
            }
            if s.order.contains(&a) {
                let n = if active == Some(a) { 20 } else { 6 };
                c.round(rect(5, r.y + 24 - n / 2, 3, n), 1, MINT)
            }
            icon(c, a, r.x + 10, r.y + 10);
        }
        if h > 480 {
            c.dot(34, h - 39, 19, 0x244551);
            c.center(rect(15, h - 58, 38, 38), "AJ", BOLD, MINT)
        }
        let first = DOCK + (w - DOCK) / 20;
        c.text(
            first,
            TOP + 23,
            &format!("WORKSPACE    /    0{}", self.space + 1),
            SMALL,
            MINT,
        );
        c.text(first, TOP + 44, SPACES[self.space], LARGE, TEXT);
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
            let r = win.r;
            shell(c, r, a, focused, win.restore.is_some());
            c.clip = rect(r.x + 2, r.y + TITLEBAR, r.w - 4, r.h - TITLEBAR - 2);
            match a {
                NOTES => note(c, r, &mut s.note, self.space, focused),
                TERM => terminal(c, r, s, self.space, self.stats, focused),
                FILES => files(c, r, &lengths),
                SETTINGS => settings(c, r, self.theme, self.speed, self.status),
                _ => (),
            }
            c.reset();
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
            c.round(rect(x, y + 6, 28, 19), 4, 0xe59646);
            c.fill(rect(x + 2, y + 8, 24, 10), 0xffedc6);
            c.round(rect(x, y + 11, 28, 15), 4, 0xffc061);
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
    c.round(r, 13, if active { 0x59877f } else { 0x3d5362 });
    c.round(r.inset(1), 12, if a == TERM { 0x09131c } else { PANEL });
    let head = if active { 0x1b333e } else { 0x162732 };
    c.round(rect(x + 1, y + 1, r.w - 2, 40), 12, head);
    c.fill(rect(x + 1, y + 24, r.w - 2, 20), head);
    c.fill(rect(x + 1, y + 43, r.w - 2, 1), EDGE);
    c.dot(x + 21, y + 22, 5, [BLUE, MINT, GOLD, DIM][a]);
    c.text(x + 36, y + 13, APPS[a], BOLD, TEXT);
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
        ["Study notes", "Build log", "Focus notes"][space],
        TITLE,
        TEXT,
    );
    let area = r.w - 52;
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

fn terminal(c: &mut Canvas, r: Rect, s: &Workspace, space: usize, stats: Stats, active: bool) {
    let (x, y) = (r.x + 22, r.y + 61);
    let bottom = r.y + r.h - 53;
    if s.history.is_empty() {
        c.mark(x, y + 6, 2);
        c.text(
            x + 66,
            y,
            &format!("Aether OS {}", env!("CARGO_PKG_VERSION")),
            HEAD,
            TEXT,
        );
        c.text(x + 66, y + 26, "x86_64   /   QEMU", SMALL, DIM);
        for (i, (k, v)) in [
            ("Workspace", String::from(SPACES[space])),
            ("Display", format!("{} x {}", c.w, c.h)),
            ("Free frames", format!("{} MiB", stats.free >> 20)),
        ]
        .iter()
        .enumerate()
        {
            let line = y + 68 + 24 * i as i32;
            c.text(x, line, k, BOLD, MINT);
            c.text(x + 113, line, v, BODY, TEXT);
        }
        if r.h > 289 {
            for (i, col) in [
                0x566b84, 0xff8998, GOLD, MINT, BLUE, 0xb8a3fc, 0x77dae6, TEXT,
            ]
            .into_iter()
            .enumerate()
            {
                c.round(rect(x + i as i32 * 25, y + 155, 22, 15), 3, col)
            }
        }
        if r.h > 338 {
            c.text(x, bottom - 34, "Type help for commands.", SMALL, DIM);
        }
    } else {
        let mut line = bottom - 33;
        for value in s.history.iter().rev() {
            let mut end = value.len();
            loop {
                let mut start = end;
                let mut w = 0;
                while start > 0 {
                    let add = advance(BODY, value.as_bytes()[start - 1]);
                    if w + add > r.w - 44 {
                        break;
                    }
                    w += add;
                    start -= 1;
                }
                if line >= y {
                    c.text(
                        x,
                        line,
                        &value[start..end],
                        BODY,
                        if value.starts_with('>') { MINT } else { TEXT },
                    );
                }
                line -= 23;
                end = start;
                if end == 0 || line < y {
                    break;
                }
            }
            if line < y {
                break;
            }
        }
    }
    c.fill(rect(x, bottom - 10, r.w - 44, 1), EDGE);
    let left = c.text(x, bottom + 4, "aether  >  ", BOLD, MINT);
    let mut line = s.command.as_str();
    while width(BODY, line) > r.x + r.w - left - 24 {
        line = &line[1..]
    }
    let end = c.text(left, bottom + 3, line, BODY, TEXT);
    if active {
        c.fill(rect(end, bottom + 2, 2, 21), MINT)
    }
}
fn files(c: &mut Canvas, r: Rect, lens: &[usize]) {
    c.text(r.x + 22, r.y + 59, "Session files", TITLE, TEXT);
    for (i, name) in SPACES.iter().enumerate() {
        let b = file_row(r, i);
        c.round(b, 7, 0x1b3340);
        icon(c, NOTES, b.x + 9, b.y + 8);
        c.text(b.x + 49, b.y + 11, &format!("{name}.txt"), BODY, TEXT);
        c.text(
            b.x + b.w - 95,
            b.y + 13,
            &format!("{} bytes", lens[i]),
            SMALL,
            DIM,
        );
    }
    if r.h >= 298 {
        c.text(
            r.x + 23,
            r.y + 254,
            "Open a note. Ctrl + S to save.",
            SMALL,
            MINT,
        );
    }
}
fn settings(c: &mut Canvas, r: Rect, theme: usize, speed: i32, status: &str) {
    c.text(r.x + 22, r.y + 53, "Wallpaper", HEAD, TEXT);
    for (i, name) in ["Lagoon", "Dusk", "Slate"].iter().enumerate() {
        let b = theme_row(r, i);
        c.round(b, 9, if i == theme { MINT } else { EDGE });
        c.round(b.inset(2), 7, [0x135059, 0x594572, 0x354c65][i]);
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
    c.text(102, 330, "Tab    Switch windows", SMALL, DIM);
    c.text(102, 351, "Alt + L    Tile windows", SMALL, DIM);
}
fn budget(c: &mut Canvas, stats: Stats) {
    let x = c.w - 320;
    let b = rect(x, TOP + 10, 308, 319);
    c.shadow(b);
    c.round(b, 13, EDGE);
    c.round(b.inset(1), 12, BAR);
    let x = x + 22;
    let y = b.y + 22;
    c.text(x, y, "MEMORY   /   LIVE", SMALL, MINT);
    c.text(x, y + 28, &format!("{} MiB", stats.free >> 20), LARGE, TEXT);
    c.text(x, y + 78, "Free physical frames", BODY, DIM);
    c.round(rect(x, y + 119, 264, 8), 4, EDGE);
    let free = (264 * stats.free / stats.usable.max(1)) as i32;
    c.round(rect(x, y + 119, free, 8), 4, MINT);
    for (i, (label, val)) in [
        ("Usable at boot", stats.usable),
        ("Mapped heap", stats.heap),
        ("Heap in use", stats.used),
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
