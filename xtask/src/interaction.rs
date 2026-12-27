//! Compare real VGA output to the interactive guest's expected state. Only
//! QEMU receives scan codes. The reference scene receives semantic actions.
use crate::{monitor::Monitor, Result};
use desktop::{
    input::{Key, Motion},
    Desktop, Stats,
};
use framebuffer::{Format, Screen};
use std::{thread::sleep, time::Duration};

pub struct Scene {
    dims: (usize, usize),
    stats: Stats,
    desk: Desktop,
}
impl Scene {
    pub fn new(dims: (usize, usize), usable: usize, free: usize, trial: u8) -> Self {
        let stats = Stats {
            usable,
            free,
            ..Stats::default()
        };
        let mut desk = Desktop::new(dims.0 as i32, dims.1 as i32, stats);
        desk.load_notes(if trial == 0 {
            [None, None, None]
        } else {
            [
                Some("Aether".into()),
                Some("build".into()),
                Some("z".into()),
            ]
        });
        desk.mount_home(if trial > 0 {
            Some("HOME1\nx 3\nok\n")
        } else {
            None
        });
        if trial > 0 {
            desk.key(Key::Alt(b'1'));
            desk.key(Key::Alt(b'l'));
            desk.key(Key::Alt(b's'));
            desk.key(Key::Text(b'2'));
            desk.key(Key::Alt(b'w'));
        }
        Self { dims, stats, desk }
    }
    pub fn check(&mut self, m: &mut Monitor, name: &str) -> Result<Vec<u8>> {
        self.desk.redraw(self.stats);
        let (w, h) = self.dims;
        let mut expected = vec![0; w * h * 3];
        Screen::new(&mut expected, w, h, w, 3, Format::Rgb)?.present(
            self.desk.pixels(),
            None,
            self.desk.pointer(),
        );
        m.capture(name, self.dims, &expected)
    }
    fn send(&self, m: &mut Monitor, cmd: &str) -> Result<()> {
        let out = m.hmp(cmd)?;
        if !out.trim().is_empty() {
            return Err(format!("monitor {cmd}: {out}").into());
        }
        sleep(Duration::from_millis(100));
        Ok(())
    }
    fn key(&mut self, m: &mut Monitor, name: &str, key: Key) -> Result<()> {
        self.send(m, &format!("sendkey {name} 35"))?;
        self.desk.key(key);
        self.desk.save_pending(|_, _| true);
        Ok(())
    }
    fn point(&mut self, m: &mut Monitor, x: i32, y: i32, buttons: u8) -> Result<()> {
        let (px, py) = self.desk.pointer();
        let (dx, dy) = (x - px as i32, y - py as i32);
        if dx == 0 && dy == 0 {
            self.send(m, &format!("mouse_button {buttons}"))?
        } else {
            // Keep a synthetic jump within the PS/2 FIFO. A physical mouse
            // sends multiple relative packets during a long movement.
            let (mut sx, mut sy) = (dx, dy);
            while sx != 0 || sy != 0 {
                let (a, b) = (sx.clamp(-240, 240), sy.clamp(-240, 240));
                self.send(m, &format!("mouse_move {a} {b}"))?;
                sx -= a;
                sy -= b;
            }
        }
        self.desk.motion(Motion { dx, dy, buttons });
        self.desk.save_pending(|_, _| true);
        Ok(())
    }
    fn command(&mut self, m: &mut Monitor, line: &str) -> Result<()> {
        for b in line.bytes() {
            let code = match b {
                32 => "spc".into(),
                b'/' => "slash".into(),
                b'>' => "shift-dot".into(),
                _ => (b as char).to_string(),
            };
            self.key(m, &code, Key::Text(b))?;
        }
        self.key(m, "ret", Key::Enter)
    }
    pub fn check_focus(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        self.key(m, "alt-2", Key::Alt(b'2'))?;
        self.key(m, "alt-n", Key::Alt(b'n'))?;
        self.check(m, &format!("{name}-build-restored"))?;
        self.key(m, "alt-3", Key::Alt(b'3'))?;
        self.check(m, &format!("{name}-focus"))?;
        self.key(m, "alt-t", Key::Alt(b't'))?;
        self.command(m, "cat /home/x")?;
        self.check(m, &format!("{name}-home-read"))?;
        self.key(m, "alt-f", Key::Alt(b'f'))?;
        self.key(m, "right", Key::Right)?;
        self.key(m, "1", Key::Text(b'1'))?;
        self.check(m, &format!("{name}-home-preview"))?;
        Ok(())
    }
    pub fn exercise(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        for b in b"ls" {
            self.key(m, &(*b as char).to_string(), Key::Text(*b))?
        }
        self.key(m, "ret", Key::Enter)?;
        self.key(m, "ctrl-shift-d", Key::ShiftCtrl(b'd'))?;
        for b in b"echo hello" {
            let code = if *b == 32 {
                "spc".to_owned()
            } else {
                (*b as char).to_string()
            };
            self.key(m, &code, Key::Text(*b))?
        }
        self.key(m, "ret", Key::Enter)?;
        let (x, y, _, _) = self.desk.app_bounds(0);
        for buttons in [0, 1, 0] {
            self.point(m, x + 34, y + 120, buttons)?
        }
        self.check(m, &format!("{name}-build"))?;
        self.key(m, "alt-t", Key::Alt(b't'))?;
        self.key(m, "ctrl-shift-t", Key::ShiftCtrl(b't'))?;
        self.key(m, "h", Key::Text(b'h'))?;
        self.key(m, "tab", Key::Tab)?;
        self.check(m, &format!("{name}-completion"))?;
        self.key(m, "ctrl-shift-k", Key::ShiftCtrl(b'k'))?;
        self.check(m, &format!("{name}-forgotten"))?;
        self.command(m, "echo ok > /home/x")?;
        self.check(m, &format!("{name}-home-write"))?;
        self.key(m, "alt-c", Key::Alt(b'c'))?;
        self.command(m, "12/4")?;
        self.check(m, &format!("{name}-calculator"))?;
        self.key(m, "esc", Key::Esc)?;
        self.key(m, "alt-p", Key::Alt(b'p'))?;
        self.check(m, &format!("{name}-privacy"))?;
        self.key(m, "ctrl-shift-k", Key::ShiftCtrl(b'k'))?;
        self.check(m, &format!("{name}-cleared"))?;
        self.key(m, "esc", Key::Esc)?;
        self.browser(m, name)?;
        self.key(m, "alt-1", Key::Alt(b'1'))?;
        for b in b"Aether" {
            let key = if *b == b'A' {
                "shift-a".to_string()
            } else {
                (*b as char).to_string()
            };
            self.key(m, &key, Key::Text(*b))?;
        }
        self.key(m, "ctrl-z", Key::Ctrl(b'z'))?;
        self.check(m, &format!("{name}-undo"))?;
        self.key(m, "ctrl-y", Key::Ctrl(b'y'))?;
        // The Save button, followed by a keyboard save on a separate workspace.
        for buttons in [0, 1, 0] {
            let (x, y, w, h) = self.desk.app_bounds(0);
            self.point(m, x + w - 62, y + h - 24, buttons)?
        }
        self.check(m, &format!("{name}-saved"))?;
        self.key(m, "alt-2", Key::Alt(b'2'))?;
        self.key(m, "alt-n", Key::Alt(b'n'))?;
        self.key(m, "ctrl-a", Key::Ctrl(b'a'))?;
        for &b in b"build" {
            self.key(m, &(b as char).to_string(), Key::Text(b))?;
        }
        self.key(m, "ctrl-s", Key::Ctrl(b's'))?;
        self.check(m, &format!("{name}-build-saved"))?;
        self.key(m, "alt-3", Key::Alt(b'3'))?;
        self.key(m, "z", Key::Text(b'z'))?;
        self.key(m, "ctrl-s", Key::Ctrl(b's'))?;
        self.check(m, &format!("{name}-focus"))?;
        self.key(m, "alt-1", Key::Alt(b'1'))?;
        for buttons in [0, 1, 0] {
            let (x, y, _, _) = self.desk.app_bounds(1);
            self.point(m, x + 100, y + 115, buttons)?
        }
        for &b in b"help" {
            self.key(m, &(b as char).to_string(), Key::Text(b))?
        }
        self.key(m, "ret", Key::Enter)?;
        self.check(m, &format!("{name}-terminal"))?;
        let (x, y, w, h) = self.desk.app_bounds(0);
        let right = x + w + 103;
        let bottom = y + h - 48;
        for (x, y, b) in [
            (x + 130, y + 21, 0),
            (x + 130, y + 21, 1),
            (x + 245, y - 15, 1),
            (x + 245, y - 15, 0),
            (right, bottom, 0),
            (right, bottom, 1),
            (right + 50, bottom + 30, 1),
            (right + 50, bottom + 30, 0),
        ] {
            self.point(m, x, y, b)?
        }
        self.check(m, &format!("{name}-resize"))?;
        self.key(m, "alt-l", Key::Alt(b'l'))?;
        self.check(m, &format!("{name}-tile"))?;
        self.point(m, right + 50, bottom + 30, 2)?;
        self.point(m, right + 50, bottom + 30, 0)?;
        self.check(m, &format!("{name}-launcher"))?;
        for buttons in [0, 1, 0] {
            self.point(m, 168, 225, buttons)?
        }
        self.check(m, &format!("{name}-files"))?;
        self.key(m, "alt-w", Key::Alt(b'w'))?;
        self.key(m, "alt-s", Key::Alt(b's'))?;
        self.key(m, "2", Key::Text(b'2'))?;
        self.key(m, "ctrl-s", Key::Ctrl(b's'))?;
        self.check(m, &format!("{name}-settings"))?;
        Ok(())
    }
}

impl Scene {
    pub fn ephemeral(dims: (usize, usize)) -> Self {
        let stats = Stats::default();
        Self {
            dims,
            stats,
            desk: Desktop::new(dims.0 as i32, dims.1 as i32, stats),
        }
    }
    pub fn browser(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        self.key(m, "alt-g", Key::Alt(b'g'))?;
        self.key(m, "ctrl-l", Key::Ctrl(b'l'))?;
        for b in b"aether://terminal" {
            let key = match b {
                b':' => "shift-semicolon".into(),
                b'/' => "slash".into(),
                _ => (*b as char).to_string(),
            };
            self.key(m, &key, Key::Text(*b))?;
        }
        self.key(m, "ret", Key::Enter)?;
        self.check(m, &format!("{name}-gxsink"))?;
        self.key(m, "ctrl-l", Key::Ctrl(b'l'))?;
        for b in b"https://example.invalid" {
            let key = match b {
                b':' => "shift-semicolon".into(),
                b'/' => "slash".into(),
                b'.' => "dot".into(),
                _ => (*b as char).to_string(),
            };
            self.key(m, &key, Key::Text(*b))?;
        }
        self.key(m, "ret", Key::Enter)?;
        self.check(m, &format!("{name}-blocked"))?;
        self.key(m, "alt-w", Key::Alt(b'w'))?;
        Ok(())
    }
    pub fn reset_private(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        self.key(m, "alt-t", Key::Alt(b't'))?;
        for b in b"echo hello > /tmp/test" {
            let key = match b {
                b' ' => "spc".into(),
                b'>' => "shift-dot".into(),
                b'/' => "slash".into(),
                _ => (*b as char).to_string(),
            };
            self.key(m, &key, Key::Text(*b))?;
        }
        self.key(m, "ret", Key::Enter)?;
        self.key(m, "up", Key::Up)?;
        self.check(m, &format!("{name}-private-terminal"))?;
        self.key(m, "alt-p", Key::Alt(b'p'))?;
        self.key(m, "ctrl-shift-x", Key::ShiftCtrl(b'x'))?;
        self.check(m, &format!("{name}-confirm"))?;
        self.key(m, "ret", Key::Enter)?;
        self.check(m, &format!("{name}-reset"))?;
        Ok(())
    }
    pub fn ram_note(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        self.key(m, "alt-n", Key::Alt(b'n'))?;
        for b in b"ephemeral" {
            self.key(m, &(*b as char).to_string(), Key::Text(*b))?
        }
        self.key(m, "ctrl-s", Key::Ctrl(b's'))?;
        self.check(m, &format!("{name}-note"))?;
        Ok(())
    }
}
