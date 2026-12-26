//! Read-only directory views. The viewer resolves by name on every paint so
//! deleting or changing a file cannot leave an obsolete copy in a workspace.
use super::*;

const TABS: [&str; 4] = ["Notes", "Home", "Temp", "System"];
#[derive(Default)]
pub(super) struct Explorer {
    tab: usize,
    first: usize,
    preview: Option<String>,
    offset: usize,
}
fn tab(r: Rect, i: usize) -> Rect {
    let width = (r.w - 32) / 4;
    rect(r.x + 16 + i as i32 * width, r.y + 53, width - 3, 32)
}
fn nav(r: Rect, i: i32) -> Rect {
    rect(r.x + r.w - 103 + i * 43, r.y + r.h - 34, 38, 27)
}
fn entries(r: Rect) -> usize {
    ((r.h - 134) / 40).clamp(3, 16) as usize
}
fn row(r: Rect, i: usize) -> Rect {
    rect(r.x + 16, r.y + 94 + i as i32 * 40, r.w - 32, 36)
}
fn lines(r: Rect) -> usize {
    ((r.h - 163) / 22).max(1) as usize
}
fn names<'a>(i: usize, home: Option<&'a ramfs::Files>, tmp: &'a ramfs::Files) -> Vec<&'a str> {
    match i {
        0 => alloc::vec!["Study.txt", "Build.txt", "Focus.txt"],
        1 => home.map_or_else(Vec::new, ramfs::Files::names),
        2 => tmp.names(),
        _ => aether_memory::service::names().collect(),
    }
}
fn data<'a>(
    i: usize,
    name: &str,
    home: Option<&'a ramfs::Files>,
    tmp: &'a ramfs::Files,
) -> Option<&'a str> {
    match i {
        1 => home?.lookup(name).ok(),
        2 => tmp.lookup(name).ok(),
        3 => aether_memory::service::read(&format!("/system/{name}")),
        _ => None,
    }
}
impl Explorer {
    fn choose(&mut self, tab: usize) {
        *self = Self {
            tab,
            ..Self::default()
        }
    }
    pub fn click(&mut self, r: Rect, x: i32, y: i32) -> Option<Key> {
        for i in 0..4 {
            if tab(r, i).contains(x, y) {
                self.choose(i);
                return None;
            }
        }
        if nav(r, 0).contains(x, y) {
            return Some(Key::PgUp);
        }
        if nav(r, 1).contains(x, y) {
            return Some(Key::PgDown);
        }
        if self.preview.is_some() {
            if y >= r.y + 90 {
                return Some(Key::Back);
            }
        } else {
            for i in 0..entries(r).min(9) {
                if row(r, i).contains(x, y) {
                    return Some(Key::Text(b'1' + i as u8));
                }
            }
        }
        None
    }
    pub fn key(
        &mut self,
        k: Key,
        r: Rect,
        home: Option<&ramfs::Files>,
        tmp: &ramfs::Files,
    ) -> Option<usize> {
        let list = names(self.tab, home, tmp);
        let step = entries(r).min(9);
        if self.first >= list.len() {
            self.first = 0
        }
        match k {
            Key::Left => self.choose((self.tab + 3) % 4),
            Key::Right => self.choose((self.tab + 1) % 4),
            Key::Esc | Key::Back => self.preview = None,
            Key::Up | Key::PgUp => {
                if self.preview.is_some() {
                    self.offset = self.offset.saturating_sub(lines(r))
                } else {
                    self.first = self.first.saturating_sub(step)
                }
            }
            Key::Down | Key::PgDown => {
                if self.preview.is_some() {
                    self.offset = (self.offset + lines(r)).min(4096)
                } else if self.first + step < list.len() {
                    self.first += step
                }
            }
            Key::Text(n @ b'1'..=b'9')
                if self.preview.is_none() && usize::from(n - b'1') < step =>
            {
                let i = self.first + usize::from(n - b'1');
                let name = list.get(i)?;
                if self.tab == 0 {
                    return Some(i);
                }
                self.preview = Some(String::from(*name));
                self.offset = 0;
            }
            _ => (),
        }
        None
    }
    pub fn draw(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        lens: &[usize],
        home: Option<&ramfs::Files>,
        tmp: &ramfs::Files,
    ) {
        for (i, label) in TABS.iter().enumerate() {
            let b = tab(r, i);
            c.round(b, 5, if i == self.tab { EDGE } else { BAR });
            c.center(b, label, BOLD, if i == self.tab { MINT } else { DIM });
        }
        let list = names(self.tab, home, tmp);
        let step = entries(r).min(9);
        let clip = c.clip;
        if self.first >= list.len() {
            self.first = 0
        }
        let hint = if let Some(name) = &self.preview {
            let body = data(self.tab, name, home, tmp).unwrap_or("File no longer available.");
            let cols = ((r.w - 40) / advance(COMPACT, b' ')).max(1) as usize;
            let mut rows = Vec::new();
            for s in body.lines() {
                if s.is_empty() {
                    rows.push("")
                }
                for chunk in s.as_bytes().chunks(cols) {
                    rows.push(core::str::from_utf8(chunk).unwrap_or("?"))
                }
            }
            if rows.is_empty() {
                rows.push("Empty file")
            }
            self.offset = self
                .offset
                .min(rows.len().saturating_sub(1) / lines(r) * lines(r));
            c.clip = clip.intersect(rect(r.x + 16, r.y + 91, r.w - 32, r.h - 130));
            c.text(r.x + 18, r.y + 93, name, BOLD, MINT);
            for (i, s) in rows.iter().skip(self.offset).take(lines(r)).enumerate() {
                c.text(r.x + 18, r.y + 121 + i as i32 * 22, s, COMPACT, TEXT);
            }
            c.clip = clip;
            format!("Back    /    Line {} of {}", self.offset + 1, rows.len())
        } else {
            if list.is_empty() {
                c.text(
                    r.x + 20,
                    r.y + 109,
                    if self.tab == 1 && home.is_none() {
                        "Home disk is offline"
                    } else {
                        "Empty directory"
                    },
                    BOLD,
                    DIM,
                );
            }
            for (i, name) in list.iter().skip(self.first).take(step).enumerate() {
                let b = row(r, i);
                let size = if self.tab == 0 {
                    lens[i]
                } else {
                    data(self.tab, name, home, tmp).map_or(0, str::len)
                };
                c.round(b, 5, BAR);
                c.text(b.x + 12, b.y + 9, &format!("{}", i + 1), BOLD, MINT);
                c.clip = clip.intersect(rect(b.x + 35, b.y, b.w - 124, b.h));
                c.text(b.x + 36, b.y + 8, name, BODY, TEXT);
                c.clip = clip;
                c.text(
                    b.x + b.w - 81,
                    b.y + 10,
                    &format!("{size} bytes"),
                    SMALL,
                    DIM,
                );
            }
            format!(
                "{}    /    {} files",
                ["Notes", "Disk (unencrypted)", "RAM", "Read only"][self.tab],
                list.len()
            )
        };
        c.text(r.x + 18, r.y + r.h - 29, &hint, SMALL, DIM);
        for (i, label) in ["<", ">"].iter().enumerate() {
            let b = nav(r, i as i32);
            c.round(b, 4, EDGE);
            c.center(b, label, BOLD, TEXT);
        }
    }
}
#[test]
fn paging_and_named_previews() {
    let mut tmp = ramfs::Files::default();
    for i in 0..16 {
        tmp.edit(&format!("echo text > /tmp/x{i:02}")).unwrap();
    }
    let r = rect(90, 62, 324, 270);
    let mut e = Explorer::default();
    let mut c = Canvas::new(640, 400);
    e.key(Key::Right, r, None, &tmp);
    e.key(Key::Text(b'1'), r, None, &tmp);
    assert!(e.preview.is_none());
    e.key(Key::Right, r, None, &tmp);
    e.key(Key::PgDown, r, None, &tmp);
    e.key(Key::Text(b'1'), r, None, &tmp);
    assert_eq!(e.preview.as_deref(), Some("x03"));
    tmp.edit("rm /tmp/x03").unwrap();
    e.draw(&mut c, r, &[0; 3], None, &tmp);
    assert!(data(2, "x03", None, &tmp).is_none());
    e.key(Key::Back, r, None, &tmp);
    let b = tab(r, 3);
    e.click(r, b.x + 4, b.y + 4);
    e.key(Key::Text(b'1'), r, None, &tmp);
    assert_eq!(e.preview.as_deref(), Some("boot.txt"));
}
