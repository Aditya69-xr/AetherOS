use crate::{
    input::Key,
    paint::{advance, BODY},
};
use alloc::{string::String, vec::Vec};

use zeroize::Zeroize;
const MAX: usize = 8192;
#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub pos: usize,
    pub select: bool,
    pub top: usize,
    pub saved: Option<String>,
    pub persistent: bool,
    pub pending: bool,
    pub failed: bool,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
}

fn clear_snapshots(list: &mut Vec<(String, usize)>) {
    for (mut snapshot, _) in list.drain(..) {
        snapshot.zeroize();
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.text.zeroize();
        self.saved.zeroize();
        clear_snapshots(&mut self.undo);
        clear_snapshots(&mut self.redo);
    }
}
impl Editor {
    fn reserve_edit(&mut self) {
        if self.text.capacity() < MAX {
            let mut next = String::with_capacity(MAX);
            next.push_str(&self.text);
            self.text.zeroize();
            self.text = next;
        }
    }
    /// All edits pass through the US ASCII keyboard or the internal clipboard.
    /// Byte offsets are therefore character boundaries.
    pub fn rows(&self, width: i32) -> Vec<(usize, usize)> {
        let mut lines = Vec::new();
        let (mut start, mut x) = (0, 0);
        for (i, ch) in self.text.bytes().enumerate() {
            if ch == b'\n' {
                lines.push((start, i));
                start = i + 1;
                x = 0;
                continue;
            }
            let w = advance(BODY, ch);
            if x + w > width && i > start {
                lines.push((start, i));
                start = i;
                x = 0
            }
            x += w;
        }
        lines.push((start, self.text.len()));
        lines
    }
    pub fn current(&self, rows: &[(usize, usize)]) -> usize {
        rows.partition_point(|&(start, _)| start <= self.pos) - 1
    }
    pub fn click(&mut self, width: i32, dx: i32, line: usize) {
        let rows = self.rows(width);
        self.select = false;
        let Some(&(start, end)) = rows.get(self.top + line) else {
            self.pos = self.text.len();
            return;
        };
        let mut x = 0;
        self.pos = start;
        for ch in self.text[start..end].bytes() {
            let w = advance(BODY, ch);
            if x + w / 2 > dx {
                break;
            }
            self.pos += 1;
            x += w;
        }
    }
    fn clear_selection(&mut self) -> bool {
        if self.select {
            self.text.zeroize();
            self.pos = 0;
            self.select = false;
            return true;
        }
        false
    }
    pub fn shows_tasks(&self) -> bool {
        self.text.is_empty()
            || (!self.select
                && self.pos == self.text.len()
                && self.text.lines().count() == 3
                && self
                    .text
                    .lines()
                    .all(|s| s.len() <= 30 && (s.starts_with("[ ] ") || s.starts_with("[x] "))))
    }
    pub fn checklist(&mut self, line: usize) {
        const TEMPLATE: &str = "[ ] Review layout\n[ ] Tune frame pacing\n[ ] Test shortcuts";
        if self.text.is_empty() && line < 3 {
            self.remember();
            self.text.zeroize();
            self.text.push_str(TEMPLATE);
        } else {
            if self
                .text
                .lines()
                .nth(line)
                .is_none_or(|s| !s.starts_with("[ ] ") && !s.starts_with("[x] "))
            {
                return;
            }
            self.remember();
        }
        let i = self
            .text
            .split('\n')
            .take(line)
            .map(|s| s.len() + 1)
            .sum::<usize>()
            + 1;
        let check = if self.text.as_bytes()[i] == b'x' {
            " "
        } else {
            "x"
        };
        self.text.replace_range(i..i + 1, check);
        self.pos = self.text.len();
        self.select = false;
    }
    pub fn checkpoint(&mut self) {
        if self.persistent {
            self.pending = true
        } else {
            self.saved.zeroize();
            self.saved = Some(self.text.clone())
        }
    }
    fn remember(&mut self) {
        if self.undo.len() == 16 {
            self.undo.remove(0).0.zeroize();
        }
        self.undo.push((self.text.clone(), self.pos));
        clear_snapshots(&mut self.redo);
    }
    pub fn revert(&mut self) {
        if self.saved.is_some() {
            self.remember();
            self.restore();
        }
    }
    pub fn restore(&mut self) {
        if let Some(s) = self.saved.as_ref() {
            self.text.zeroize();
            self.text.clone_from(s);
            self.pos = self.text.len();
            self.select = false
        }
    }
    pub fn key(&mut self, k: Key, width: i32, clipboard: &mut String) {
        use Key::*;
        if matches!(k,Text(ch) if !(32..=126).contains(&ch)) {
            return;
        }
        if matches!(k, Ctrl(b'z' | b'y')) {
            let (from, to) = if k == Ctrl(b'z') {
                (&mut self.undo, &mut self.redo)
            } else {
                (&mut self.redo, &mut self.undo)
            };
            if let Some((text, pos)) = from.pop() {
                to.push((core::mem::replace(&mut self.text, text), self.pos));
                self.pos = pos;
                self.select = false;
            }
            return;
        }
        if matches!(k, Text(_) | Enter | Back | Delete | Ctrl(b'v'))
            || k == Ctrl(b'x') && self.select
        {
            self.remember()
        }
        match k {
            Ctrl(b'a') => {
                self.select = !self.text.is_empty();
                self.pos = self.text.len();
                return;
            }
            Ctrl(b'c' | b'x') => {
                if self.select {
                    zeroize::Zeroize::zeroize(clipboard);
                    clipboard.clone_from(&self.text);
                    if k == Ctrl(b'x') {
                        self.clear_selection();
                    }
                }
                return;
            }
            Ctrl(b'v') => {
                if clipboard.is_empty() {
                    return;
                }
                self.clear_selection();
                let len = clipboard.len().min(MAX - self.text.len());
                self.reserve_edit();
                self.text.insert_str(self.pos, &clipboard[..len]);
                self.pos += len;
            }
            Ctrl(b's') => self.checkpoint(),
            Ctrl(b'r') => self.revert(),
            Back | Delete => {
                if !self.clear_selection() {
                    if k == Back && self.pos > 0 {
                        self.pos -= 1;
                        self.text.remove(self.pos);
                    }
                    if k == Delete && self.pos < self.text.len() {
                        self.text.remove(self.pos);
                    }
                }
            }
            Left => {
                self.pos = if self.select {
                    0
                } else {
                    self.pos.saturating_sub(1)
                }
            }
            Right => {
                self.pos = if self.select {
                    self.text.len()
                } else {
                    (self.pos + 1).min(self.text.len())
                }
            }
            Home | End | Up | Down => {
                let lines = self.rows(width);
                let row = self.current(&lines);
                let (a, b) = lines[row];
                let dest = if k == Up {
                    row.saturating_sub(1)
                } else {
                    (row + 1).min(lines.len() - 1)
                };
                self.pos = match k {
                    Home => a,
                    End => b,
                    _ => (lines[dest].0 + self.pos - a).min(lines[dest].1),
                };
                // A soft wrap shares a boundary with the next row.
                if k == End && lines.get(row + 1).is_some_and(|r| r.0 == b) {
                    self.pos = b.saturating_sub(1)
                }
            }
            Text(_) | Enter => {
                self.clear_selection();
                if self.text.len() < MAX {
                    let c = match k {
                        Text(ch) if ch.is_ascii_graphic() || ch == 32 => ch,
                        Enter => b'\n',
                        _ => return,
                    };
                    self.reserve_edit();
                    self.text.insert(self.pos, c as char);
                    self.pos += 1;
                }
            }
            _ => (),
        }
        self.select = false;
    }
}
