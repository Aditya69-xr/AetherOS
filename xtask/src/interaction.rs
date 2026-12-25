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
            [Some("Aether".into()), None, Some("z".into())]
        });
        if trial > 0 {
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
            self.send(m, &format!("mouse_move {dx} {dy}"))?
        }
        self.desk.motion(Motion { dx, dy, buttons });
        self.desk.save_pending(|_, _| true);
        Ok(())
    }
    pub fn check_focus(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        self.key(m, "alt-3", Key::Alt(b'3'))?;
        self.check(m, &format!("{name}-focus"))?;
        Ok(())
    }
    pub fn exercise(&mut self, m: &mut Monitor, name: &str) -> Result<()> {
        if self.dims != (1280, 720) {
            return Err("scripted click test requires the QEMU 1280x720 profile".into());
        }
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
            self.point(m, 650, 604, buttons)?
        }
        self.check(m, &format!("{name}-saved"))?;
        self.key(m, "alt-3", Key::Alt(b'3'))?;
        self.key(m, "z", Key::Text(b'z'))?;
        self.key(m, "ctrl-s", Key::Ctrl(b's'))?;
        self.check(m, &format!("{name}-focus"))?;
        self.key(m, "alt-1", Key::Alt(b'1'))?;
        for buttons in [0, 1, 0] {
            self.point(m, 880, 410, buttons)?
        }
        for &b in b"help" {
            self.key(m, &(b as char).to_string(), Key::Text(b))?
        }
        self.key(m, "ret", Key::Enter)?;
        self.check(m, &format!("{name}-terminal"))?;
        for (x, y, b) in [
            (300, 205, 0),
            (300, 205, 1),
            (505, 145, 1),
            (505, 145, 0),
            (915, 550, 0),
            (915, 550, 1),
            (1011, 604, 1),
            (1011, 604, 0),
        ] {
            self.point(m, x, y, b)?;
        }
        self.check(m, &format!("{name}-resize"))?;
        self.key(m, "alt-l", Key::Alt(b'l'))?;
        self.check(m, &format!("{name}-tile"))?;
        self.point(m, 1011, 604, 2)?;
        self.point(m, 1011, 604, 0)?;
        self.check(m, &format!("{name}-launcher"))?;
        for buttons in [0, 1, 0] {
            self.point(m, 168, 245, buttons)?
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
