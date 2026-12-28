//! A local video surface. No URLs, file names or decoder-owned pointers.
use super::*;

const FRAMES: u32 = 160;
pub(super) struct Movie {
    pixels: Vec<u32>,
    index: u32,
    paused: bool,
    failed: bool,
}
impl Desktop {
    pub fn video_session(&self) -> Option<(u64, bool)> {
        let m = self.video.as_ref()?;
        (!m.failed && m.index < FRAMES).then_some((self.generation, !m.paused))
    }

    pub fn publish_video(&mut self, data: &mut Vec<u32>) {
        if self.video_session() != Some((self.generation, true)) || data.len() != 320 * 180 {
            return;
        }
        let m = self.video.as_mut().unwrap();
        core::mem::swap(&mut m.pixels, data);
        m.index += 1;
        let r = gxsink::window(self.w, self.h);
        self.refresh(rect(r.x + 10, r.y + 38, r.w - 20, r.h - 48))
    }

    pub fn video_error(&mut self) {
        if let Some(m) = &mut self.video {
            m.failed = true;
            self.refresh(gxsink::window(self.w, self.h))
        }
    }

    fn start_video(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.video = Some(Movie {
            pixels: alloc::vec![0;320*180],
            index: 0,
            paused: false,
            failed: false,
        });
    }

    pub(super) fn video_key(&mut self, k: Key) -> bool {
        use Key::*;
        if let Some(m) = &mut self.video {
            match k {
                Esc | Ctrl(b'm') => self.video = None,
                Close | Alt(b'w') => {
                    self.close_browser();
                    self.dirty = true;
                }
                Text(b' ') if m.failed || m.index == FRAMES => self.start_video(),
                Text(b' ') => m.paused = !m.paused,
                _ => return true,
            }
        } else if k == Ctrl(b'm')
            && self.browser.is_some()
            && self.resolver.is_some_and(reader::native)
        {
            if self
                .browser
                .iter()
                .chain(&self.tabs)
                .any(|b| b.remote.as_ref().is_some_and(|p| p.serial.is_some()))
            {
                return true;
            }
            self.start_video()
        } else {
            return false;
        }
        self.refresh(gxsink::window(self.w, self.h).inset(-19));
        true
    }
    pub(super) fn video_click(&mut self) {
        let r = gxsink::window(self.w, self.h);
        if r.contains(self.x, self.y) {
            self.video_key(if self.y < r.y + 38 {
                Key::Esc
            } else {
                Key::Text(b' ')
            });
        }
    }
}
impl Movie {
    pub(super) fn draw(&self, c: &mut Canvas) {
        let r = gxsink::window(c.w, c.h);
        let right = r.x + r.w;
        let bottom = r.y + r.h;
        let accent = 0x86e3cf;
        c.round(r, 14, EDGE);
        c.round(r.inset(1), 13, 0x10151e);
        c.text(r.x + 22, r.y + 11, "Gxsink", BOLD, accent);
        c.text(r.x + 96, r.y + 11, "Dusk Orbit", BOLD, TEXT);
        c.text(right - 223, r.y + 11, "LOCAL   /   VP8", BOLD, DIM);
        c.text(right - 93, r.y + 11, "Esc   Back", BOLD, TEXT);
        let scale = ((r.w - 28) / 320).min((r.h - 84) / 180).clamp(1, 3);
        let v = rect(
            r.x + (r.w - 320 * scale) / 2,
            r.y + 38 + (r.h - 84 - 180 * scale) / 2,
            320 * scale,
            180 * scale,
        );
        let visible = v.intersect(c.clip).intersect(r.inset(10));
        for y in visible.y..visible.y + visible.h {
            let row = ((y - v.y) / scale * 320) as usize;
            let start = (y * c.w + visible.x) as usize;
            for (dx, pixel) in c.data[start..start + visible.w as usize]
                .iter_mut()
                .enumerate()
            {
                *pixel = self.pixels[row + ((visible.x - v.x + dx as i32) / scale) as usize];
            }
        }
        let track = rect(v.x, bottom - 42, v.w, 3);
        c.fill(track, EDGE);
        c.fill(
            Rect {
                w: track.w * self.index as i32 / FRAMES as i32,
                ..track
            },
            accent,
        );
        let action = if self.failed {
            "Decode failed    /    Space   Retry"
        } else if self.index == FRAMES {
            "Space   Replay"
        } else if self.paused {
            "Space   Resume"
        } else {
            "Space   Pause"
        };
        c.text(v.x, bottom - 31, action, BOLD, accent);
        if v.w > 500 {
            c.text(
                v.x + v.w / 2 - 81,
                bottom - 31,
                "320 x 180    /    20 fps    /    Silent",
                SMALL,
                DIM,
            );
        }
        c.text(
            v.x + v.w - 104,
            bottom - 31,
            &format!("0:0{}   /   0:08", self.index / 20),
            BOLD,
            TEXT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_only_pause_replay_and_clear() {
        let mut desk = Desktop::new(1024, 768, Stats::default());
        desk.enable_reader(LAB);
        desk.key(Key::Ctrl(b'm'));
        assert_eq!(desk.video_session(), None);
        desk.enable_reader(NATIVE);
        desk.key(Key::Ctrl(b'm'));
        assert_eq!(desk.video_session(), Some((1, true)));
        assert!(desk.take_request().is_none());
        desk.key(Key::Text(b' '));
        let mut pixels = alloc::vec![1;320*180];
        desk.publish_video(&mut pixels);
        assert_eq!(desk.video.as_ref().unwrap().index, 0);
        desk.key(Key::Text(b' '));
        for _ in 0..FRAMES {
            desk.publish_video(&mut pixels);
        }
        assert_eq!(desk.video_session(), None);
        desk.key(Key::Text(b' '));
        assert_eq!(desk.video_session(), Some((2, true)));
        desk.key(Key::Esc);
        assert!(desk.video.is_none() && desk.browser.is_some());
        desk.key(Key::Ctrl(b'm'));
        desk.key(Key::Alt(b'p'));
        assert!(desk.video.is_none() && desk.browser.is_none());
    }
}
