//! Versioned workspace geometry only. No command strings, app memory or note data.
use super::*;
use core::fmt::Write;

#[derive(Default)]
struct Layout {
    windows: [Option<Window>; 3],
    order: Vec<usize>,
}
fn number(words: &mut core::str::SplitAsciiWhitespace<'_>, max: i32) -> Option<i32> {
    let v = words.next()?.parse::<i32>().ok()?;
    (0..=max).contains(&v).then_some(v)
}

impl Desktop {
    pub(super) fn layout(&self) -> String {
        let mut out = format!(
            "A1 {} {} {} {} {}",
            self.w, self.h, self.space, self.theme, self.speed
        );
        for ws in &self.spaces {
            let apps = ws.order.iter().copied().filter(|&id| id != SETTINGS);
            let _ = write!(out, " {}", apps.clone().count());
            for id in apps {
                let win = ws.win[id];
                let _ = write!(
                    out,
                    " {} {} {}",
                    id,
                    win.hidden as u8,
                    win.restore.is_some() as u8
                );
                for r in [Some(win.r), win.restore].into_iter().flatten() {
                    let _ = write!(out, " {} {} {} {}", r.x, r.y, r.w, r.h);
                }
            }
        }
        out
    }

    pub fn restore_layout(&mut self, description: &str) -> Option<()> {
        let mut words = description.split_ascii_whitespace();
        if words.next()? != "A1" {
            return None;
        }
        let w = number(&mut words, 1920)?;
        let h = number(&mut words, 1080)?;
        let selected = number(&mut words, 2)? as usize;
        let theme = number(&mut words, 2)? as usize;
        let speed = number(&mut words, 2)?;
        if w < 640 || h < 400 || speed == 0 {
            return None;
        }
        let mut layouts: [Layout; 3] = Default::default();
        for layout in &mut layouts {
            let count = number(&mut words, 3)?;
            for _ in 0..count {
                let id = number(&mut words, 2)? as usize;
                if layout.windows[id].is_some() {
                    return None;
                }
                let hidden = number(&mut words, 1)? == 1;
                let maximized = number(&mut words, 1)? == 1;
                let mut decode = || {
                    let x = number(&mut words, w)?;
                    let y = number(&mut words, h)?;
                    let width = number(&mut words, w)?;
                    let height = number(&mut words, h)?;
                    if width < 324 || height < 270 || x + width > w || y + height > h {
                        return None;
                    }
                    Some(fit(
                        rect(
                            x * self.w / w,
                            y * self.h / h,
                            width * self.w / w,
                            height * self.h / h,
                        ),
                        self.w,
                        self.h,
                    ))
                };
                let r = decode()?;
                let restore = if maximized { Some(decode()?) } else { None };
                layout.windows[id] = Some(Window { r, hidden, restore });
                layout.order.push(id);
            }
        }
        if words.next().is_some() {
            return None;
        }
        // Commit after validating every workspace, including hidden windows.
        for (ws, state) in self.spaces.iter_mut().zip(layouts) {
            ws.order = state.order;
            for (id, win) in state.windows.into_iter().enumerate() {
                if let Some(win) = win {
                    ws.win[id] = win
                }
            }
        }
        self.workspace(selected);
        self.set_theme(theme);
        self.speed = speed;
        self.dirty = true;
        Some(())
    }
    pub(super) fn request_layout(&mut self, clear: bool) {
        if !self.spaces[0].note.persistent {
            self.status = "Disk unavailable";
            return;
        }
        self.pending_layout = Some(if clear { String::new() } else { self.layout() });
    }
}

pub(super) fn layout_button(r: Rect, clear: bool) -> Rect {
    rect(
        r.x + 20 + if clear { 147 } else { 0 },
        r.y + 209,
        if clear { 117 } else { 136 },
        32,
    )
}
