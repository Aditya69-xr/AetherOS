use alloc::{vec, vec::Vec};

pub const TEXT: u32 = 0xeef5fa;
pub const DIM: u32 = 0x9db5c2;
pub const MINT: u32 = 0x8ce7cd;
pub const EDGE: u32 = 0x2a404b;
pub const BAR: u32 = 0x0c1922;
pub const PANEL: u32 = 0x12242e;
pub const BLUE: u32 = 0x78baff;
pub const GOLD: u32 = 0xffc57b;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inset(self, d: i32) -> Rect {
        rect(self.x + d, self.y + d, self.w - 2 * d, self.h - 2 * d)
    }
}

const INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/metrics"));
const PIXELS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pixels"));
pub const SMALL: usize = 0;
pub const BOLD: usize = 1;
pub const BODY: usize = 2;
pub const HEAD: usize = 3;
pub const TITLE: usize = 4;
pub const LARGE: usize = 5;
fn glyph(font: usize, ch: u8) -> &'static [u8] {
    let i = (font * 95 + ch.clamp(32, 126) as usize - 32) * 9;
    &INDEX[i..i + 9]
}
pub fn advance(font: usize, ch: u8) -> i32 {
    glyph(font, ch)[8] as i32
}
pub fn width(font: usize, s: &str) -> i32 {
    s.bytes().map(|ch| advance(font, ch)).sum()
}

pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let rb = 0xff00ff;
    let g = 0xff00;
    ((((a & rb) * (256 - t) + (b & rb) * t) >> 8) & rb)
        | ((((a & g) * (256 - t) + (b & g) * t) >> 8) & g)
}

pub struct Canvas {
    pub data: Vec<u32>,
    pub w: i32,
    pub h: i32,
    pub clip: Rect,
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            data: vec![0; (w * h) as usize],
            w,
            h,
            clip: rect(0, 0, w, h),
        }
    }
    pub fn reset(&mut self) {
        self.clip = rect(0, 0, self.w, self.h)
    }
    pub fn fill(&mut self, r: Rect, c: u32) {
        let l = r.x.max(self.clip.x).max(0);
        let end = (r.x + r.w).min(self.clip.x + self.clip.w).min(self.w);
        if end <= l {
            return;
        }
        for y in r.y.max(0).max(self.clip.y)..(r.y + r.h).min(self.h).min(self.clip.y + self.clip.h)
        {
            let start = y * self.w;
            self.data[(start + l) as usize..(start + end) as usize].fill(c);
        }
    }
    pub fn round(&mut self, r: Rect, radius: i32, c: u32) {
        let n = radius.min(r.w / 2).min(r.h / 2).max(0);
        self.fill(rect(r.x, r.y + n, r.w, r.h - 2 * n), c);
        for y in 0..n {
            let dy = 2 * (n - y) - 1;
            let mut x = 0;
            while (2 * (n - x) - 1).pow(2) + dy * dy > 4 * n * n {
                x += 1
            }
            for row in [r.y + y, r.y + r.h - y - 1] {
                self.fill(rect(r.x + x, row, r.w - 2 * x, 1), c)
            }
        }
    }
    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.round(rect(x - r, y - r, 2 * r, 2 * r), r, c)
    }
    pub fn line(&mut self, x: i32, y: i32, a: i32, b: i32, size: i32, c: u32) {
        let steps = (a - x).abs().max((b - y).abs()).max(1);
        for i in 0..=steps {
            self.fill(
                rect(x + (a - x) * i / steps, y + (b - y) * i / steps, size, size),
                c,
            );
        }
    }
    pub fn mark(&mut self, x: i32, y: i32, u: i32) {
        for j in 0..20 * u {
            self.fill(rect(x + 10 * u - j / 2, y + j, 4 * u, 1), MINT);
            if j >= 4 * u {
                let end = x + 14 * u + j / 2;
                let start = if j >= 16 * u {
                    x + 12 * u + (20 * u - j) / 2
                } else {
                    end - 4 * u
                };
                self.fill(rect(start, y + j, end - start, 1), BLUE);
            }
        }
    }
    pub fn text(&mut self, mut x: i32, y: i32, s: &str, font: usize, c: u32) -> i32 {
        for ch in s.bytes() {
            if x >= self.clip.x + self.clip.w {
                break;
            }
            let g = glyph(font, ch);
            let offset = u32::from_le_bytes([g[0], g[1], g[2], g[3]]) as usize;
            let left = x + (g[6] as i8) as i32;
            let top = y + (g[7] as i8) as i32;
            for j in 0..g[5] as i32 {
                let py = top + j;
                if py < 0 || py >= self.h {
                    continue;
                }
                for i in 0..g[4] as i32 {
                    let px = left + i;
                    if px >= 0 && px < self.w && self.clip.contains(px, py) {
                        let a = PIXELS[offset + (j * g[4] as i32 + i) as usize] as u32;
                        let p = &mut self.data[(py * self.w + px) as usize];
                        *p = mix(*p, c, a);
                    }
                }
            }
            x += g[8] as i32;
        }
        x
    }
    pub fn center(&mut self, r: Rect, s: &str, font: usize, c: u32) {
        let h = [13, 14, 16, 18, 25, 36][font];
        self.text(
            r.x + (r.w - width(font, s)) / 2,
            r.y + (r.h - h) / 2 - 2,
            s,
            font,
            c,
        );
    }
    pub fn shadow(&mut self, r: Rect) {
        for k in 0..12 {
            let t = rect(r.x - k, r.y + 7 - k, r.w + k * 2, r.h + k * 2);
            for y in t.y.max(0)..(t.y + t.h).min(self.h) {
                let d = (y - t.y).min(t.y + t.h - 1 - y);
                let pad = (10 - d).max(0) / 2;
                let x0 = (t.x + pad).max(0);
                let x1 = (t.x + t.w - pad).min(self.w);
                // Skip the opaque centre of the window, including when dragging.
                let mid = y > r.y + 12 && y < r.y + r.h - 12;
                let (left, right) = if mid {
                    (r.x + 9, r.x + r.w - 8)
                } else {
                    (x1, x1)
                };
                for x in (x0..left.min(x1)).chain(right.max(x0)..x1) {
                    let p = &mut self.data[(y * self.w + x) as usize];
                    *p = mix(*p, 0, 14)
                }
            }
        }
    }
}

// The wallpaper is built in RAM once per palette change. Each ribbon uses
// two cubic curves sampled by column and a precomputed colour ramp.
pub fn wallpaper(w: i32, h: i32, theme: usize, data: &mut [u32]) {
    let (base, glow, high, mid, low) = match theme {
        1 => (0x140f29, 0x524777, 0xfcbabe, 0xa57ddd, 0x424293),
        2 => (0x0e1c29, 0x24384d, 0x85bddb, 0x4a6c92, 0x22334a),
        _ => (0x061322, 0x19545f, 0x82f6d9, 0x159c93, 0x236697),
    };
    debug_assert_eq!(data.len(), (w * h) as usize);
    let mut ramp = [[0; 256]; 3];
    for (i, colors) in ramp.iter_mut().enumerate() {
        let rim = [high, mid, 0x75c5f1][i];
        let inner = [mid, low, low][i];
        for (j, p) in colors.iter_mut().enumerate() {
            let t = j as u32;
            *p = if t < 4 {
                mix(rim, inner, t * 30)
            } else if t < 64 {
                mix(inner, base, (t - 4) * 3)
            } else if t < 160 {
                mix(mix(inner, base, 180), base, (t - 64) / 2)
            } else {
                mix(base, inner, (t - 160) * 2)
            };
            if j % 6 == 0 && t > 7 {
                *p = mix(*p, rim, 7)
            }
        }
    }
    for x in 0..w {
        let t = x as u32 * 8192 / w as u32;
        let u = 8192 - t;
        let curve = |[a, b, c, d]: [i64; 4]| {
            let (u, t) = (u as i64, t as i64);
            (((a * u * u * u + 3 * b * u * u * t + 3 * c * u * t * t + d * t * t * t) * h as i64)
                >> 39) as i32
                / 1000
        };
        let bands = [
            (
                curve([350, 950, -450, -140]),
                curve([730, 1020, -240, 300]),
                1,
            ),
            (curve([600, 355, -315, 405]), curve([770, 570, 10, 840]), 0),
            (
                curve([890, 1220, -75, 204]),
                curve([1550, 1360, 220, 1030]),
                0,
            ),
            (
                curve([790, 340, 1300, 585]),
                curve([1200, 560, 1530, 990]),
                1,
            ),
            (
                curve([1040, 1410, 510, 804]),
                curve([1420, 1530, 790, 1220]),
                2,
            ),
        ];
        let light = (t.min(u) / 16).min(255);
        for y in 0..h {
            let mut p = mix(base, glow, light / 2 + ((y as u32 * 100) / h as u32));
            for (a, b, idx) in bands {
                if y >= a && y < b {
                    let n = (y - a) * 255 / (b - a);
                    p = mix(ramp[idx][n as usize], p, 25 + light / 6);
                }
            }
            data[(y * w + x) as usize] = p;
        }
    }
}
