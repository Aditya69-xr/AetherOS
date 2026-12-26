#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Text(u8),
    Enter,
    Back,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Esc,
    Tab,
    Menu,
    Alt(u8),
    Ctrl(u8),
    ShiftCtrl(u8),
    PgUp,
    PgDown,
    WordLeft,
    WordRight,
    Close,
}
#[derive(Default)]
pub struct Keyboard {
    shift: u8,
    ctrl: bool,
    alt: bool,
    caps: bool,
    ext: bool,
    skip: u8,
}
impl Keyboard {
    /// US keyboard, i8042 translated scan set 1. Release codes only change modifiers.
    pub fn byte(&mut self, b: u8) -> Option<Key> {
        if self.skip != 0 {
            self.skip -= 1;
            return None;
        }
        if b == 0xe1 {
            self.skip = 5;
            return None;
        }
        if b == 0xe0 {
            self.ext = true;
            return None;
        }
        let ext = core::mem::take(&mut self.ext);
        let (down, k) = (b & 128 == 0, b & 127);
        match k {
            42 | 54 if !ext => {
                let mask = if k == 42 { 1 } else { 2 };
                if down {
                    self.shift |= mask
                } else {
                    self.shift &= !mask
                }
                return None;
            }
            29 => {
                self.ctrl = down;
                return None;
            }
            56 => {
                self.alt = down;
                return None;
            }
            58 if down => {
                self.caps = !self.caps;
                return None;
            }
            _ if !down => return None,
            _ => (),
        }
        use Key::*;
        Some(match k {
            1 => Esc,
            14 => Back,
            15 if self.alt => Alt(b'\t'),
            15 if self.ctrl => Ctrl(b'\t'),
            15 => Tab,
            28 => Enter,
            59 | 91 | 92 => Menu,
            62 if self.alt => Close,
            71 => Home,
            72 => Up,
            73 => PgUp,
            81 => PgDown,
            75 if self.ctrl => WordLeft,
            77 if self.ctrl => WordRight,
            75 => Left,
            77 => Right,
            79 => End,
            80 => Down,
            83 => Delete,
            53 if ext => Text(b'/'),
            _ if ext => return None,
            _ => {
                let normal = b"  1234567890-=  qwertyuiop[]  asdfghjkl;'` \\zxcvbnm,./";
                let shifted = b"  !@#$%^&*()_+  QWERTYUIOP{}  ASDFGHJKL:\"~ |ZXCVBNM<>?";
                let ch = if k == 57 {
                    b' '
                } else {
                    *normal.get(k as usize)?
                };
                if self.alt {
                    return Some(Alt(ch));
                }
                if self.ctrl {
                    return Some(if self.shift != 0 {
                        ShiftCtrl(ch)
                    } else {
                        Ctrl(ch)
                    });
                }
                if k != 57 && ((self.shift != 0) ^ (self.caps && ch.is_ascii_lowercase())) {
                    Text(shifted[k as usize])
                } else {
                    Text(ch)
                }
            }
        })
    }
}

#[derive(Default)]
pub struct Mouse {
    packet: [u8; 3],
    count: usize,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Motion {
    pub dx: i32,
    pub dy: i32,
    pub buttons: u8,
}
impl Mouse {
    pub fn byte(&mut self, b: u8) -> Option<Motion> {
        if self.count == 0 && b & 8 == 0 {
            return None;
        }
        self.packet[self.count] = b;
        self.count += 1;
        if self.count != 3 {
            return None;
        }
        self.count = 0;
        let [f, x, y] = self.packet;
        let decode = |v: u8, sign, overflow| {
            if f & overflow != 0 {
                0
            } else {
                v as i32 - if f & sign != 0 { 256 } else { 0 }
            }
        };
        Some(Motion {
            dx: decode(x, 16, 64),
            dy: -decode(y, 32, 128),
            buttons: f & 7,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fuzz_input_streams_with_fixed_seed() {
        let mut k = Keyboard::default();
        let mut m = Mouse::default();
        let mut seed = 0x3753_6e29u32;
        for _ in 0..262144 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let b = (seed >> 24) as u8;
            let key = k.byte(b);
            if b >= 128 {
                assert!(key.is_none())
            }
            if let Some(Key::Text(c)) = key {
                assert!((32..=126).contains(&c))
            }
            if let Some(event) = m.byte(b) {
                assert!((-256..=255).contains(&event.dx));
                assert!((-255..=256).contains(&event.dy));
                assert!(event.buttons < 8);
            }
            assert!(k.skip <= 5 && k.shift < 4 && m.count < 3);
        }
    }
    #[test]
    fn modifiers_and_releases() {
        let mut k = Keyboard::default();
        assert_eq!(k.byte(30), Some(Key::Text(b'a')));
        assert_eq!(k.byte(158), None);
        k.byte(42);
        k.byte(54);
        k.byte(170);
        assert_eq!(k.byte(30), Some(Key::Text(b'A')));
        k.byte(182);
        k.byte(56);
        assert_eq!(k.byte(3), Some(Key::Alt(b'2')));
        k.byte(184);
        k.byte(0xe0);
        assert_eq!(k.byte(75), Some(Key::Left));
        assert_eq!(k.byte(57), Some(Key::Text(b' ')));
    }
    #[test]
    fn packet_sync_signed_motion_and_overflow() {
        let mut m = Mouse::default();
        for b in [0, 0x39, 250] {
            assert_eq!(m.byte(b), None)
        }
        assert_eq!(
            m.byte(240),
            Some(Motion {
                dx: -6,
                dy: 16,
                buttons: 1
            })
        );
        m.byte(0xc8);
        m.byte(22);
        assert_eq!(
            m.byte(93),
            Some(Motion {
                dx: 0,
                dy: 0,
                buttons: 0
            })
        );
    }
}
