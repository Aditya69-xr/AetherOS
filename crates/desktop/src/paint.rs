use alloc::{vec, vec::Vec};

pub const TEXT: u32 = 0xeef5fa;
pub const DIM: u32 = 0xa5afb9;
pub const MINT: u32 = 0xa0c9ee;
pub const EDGE: u32 = 0x343b45;
pub const BAR: u32 = 0x101216;
pub const PANEL: u32 = 0x181b20;
pub const BLUE: u32 = 0x91b9dc;
pub const GOLD: u32 = 0xe1bd87;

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
    pub fn intersect(self, b: Self) -> Self {
        let x = self.x.max(b.x);
        let y = self.y.max(b.y);
        rect(
            x,
            y,
            ((self.x + self.w).min(b.x + b.w) - x).max(0),
            ((self.y + self.h).min(b.y + b.h) - y).max(0),
        )
    }
    pub fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        rect(
            x,
            y,
            (self.x + self.w).max(b.x + b.w) - x,
            (self.y + self.h).max(b.y + b.h) - y,
        )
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
pub const MONO: usize = 6;
pub const COMPACT: usize = 7;
pub const LABEL: usize = 8;
pub const WINDOW: usize = 9;
pub const LILAC: u32 = 0xb3c7da;
pub const INK: u32 = 0x101215;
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
            let first = (self.clip.y.max(0) - top).max(0);
            let last = (self.h.min(self.clip.y + self.clip.h) - top).min(g[5] as i32);
            let start = (self.clip.x.max(0) - left).max(0);
            let end = (self.w.min(self.clip.x + self.clip.w) - left).min(g[4] as i32);
            for j in first..last {
                let py = top + j;
                for i in start..end {
                    let px = left + i;
                    {
                        let a = PIXELS[offset + (j * g[4] as i32 + i) as usize] as u32;
                        if a == 0 {
                            continue;
                        }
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
        let h = [13, 14, 16, 18, 25, 36, 19, 15, 19, 21][font];
        self.text(
            r.x + (r.w - width(font, s)) / 2,
            r.y + (r.h - h) / 2 - 2,
            s,
            font,
            c,
        );
    }
    pub fn shadow(&mut self, r: Rect) {
        for k in [1, 5, 10] {
            let t = rect(r.x - k, r.y + 7 - k, r.w + k * 2, r.h + k * 2);
            for y in t.y.max(self.clip.y)..(t.y + t.h).min(self.clip.y + self.clip.h) {
                let d = (y - t.y).min(t.y + t.h - 1 - y);
                let pad = (10 - d).max(0) / 2;
                let x0 = (t.x + pad).max(self.clip.x);
                let x1 = (t.x + t.w - pad).min(self.clip.x + self.clip.w);
                // Skip the opaque centre of the window, including when dragging.
                let mid = y >= r.y && y < r.y + r.h;
                let (left, right) = if mid {
                    (r.x + 14, r.x + r.w - 14)
                } else {
                    (x1, x1)
                };
                for x in (x0..left.min(x1)).chain(right.max(x0)..x1) {
                    let p = &mut self.data[(y * self.w + x) as usize];
                    *p = mix(*p, 0, 42)
                }
            }
        }
    }
}

// Cubic interpolation across a ribbon silhouette, in thousandths of the
// display height. No float or texture fetch is needed in the guest.
fn spline(knots: &[i32; 11], x: i32, w: i32) -> i32 {
    let u = x * 10 * 1024 / w;
    let i = (u / 1024) as usize;
    let t = u % 1024;
    let [a, b, c, d] = [
        knots[i.saturating_sub(1)],
        knots[i],
        knots[i + 1],
        knots[(i + 2).min(10)],
    ];
    let a3 = -a + 3 * b - 3 * c + d;
    let a2 = 2 * a - 5 * b + 4 * c - d;
    b + (((a3 * t / 1024 + a2) * t / 1024 + c - a) * t / 2048)
}
pub fn wallpaper(w: i32, h: i32, theme: usize, data: &mut [u32]) {
    if theme == 0 {
        // Graphite folds. Render once into the background cache.
        for y in 0..h {
            let v = y * 1024 / h;
            for x in 0..w {
                let u = x * 1024 / w;
                let z = u * 3 / 4 + v * 2 / 3;
                let (a, b, t) = match z {
                    0..=416 => (0x10141a, 0x35414e, z * 255 / 416),
                    417..=744 => (0x171c24, 0x273441, (z - 417) * 255 / 327),
                    745..=990 => (0x10141a, 0x394754, (z - 745) * 255 / 245),
                    _ => (0x161d26, 0x202933, (z - 991) * 255 / 470),
                };
                data[(y * w + x) as usize] = mix(mix(a, b, t as u32), 0x090c10, (v / 7) as u32);
            }
        }
        return;
    }
    let (base, light, jade, blue, pearl) = match theme {
        1 => (0x100d20, 0x301434, 0xe2699e, 0x7850d8, 0xffceac),
        2 => (0x090e18, 0x141f35, 0x73869e, 0x455b8d, 0xb1d6ff),
        _ => (0x030918, 0x062545, 0x09c9cc, 0x355cea, 0x81ffef),
    };
    let shapes = [
        (
            [-200, -140, -70, 32, 138, 190, 153, 32, -32, -127, -255],
            [298, 347, 374, 388, 359, 321, 231, 124, 168, 98, -140],
            blue,
        ),
        (
            [1280, 1140, 980, 863, 782, 790, 791, 635, 468, 201, -158],
            [1460, 1240, 1040, 962, 956, 951, 920, 732, 558, 367, 85],
            blue,
        ),
        (
            [1120, 1040, 912, 806, 804, 846, 754, 451, 205, 35, -138],
            [1254, 1110, 990, 943, 969, 929, 864, 621, 350, 213, -60],
            jade,
        ),
        (
            [1015, 927, 873, 901, 945, 895, 634, 353, 158, -45, -162],
            [1236, 1060, 945, 920, 974, 1012, 890, 517, 223, 105, -81],
            jade,
        ),
        (
            [1084, 940, 890, 890, 926, 920, 821, 619, 472, 362, 121],
            [1170, 1133, 1050, 940, 984, 1008, 861, 702, 531, 381, 240],
            blue,
        ),
    ];
    for x in 0..w {
        let g = x * 256 / w;
        let bg = mix(base, light, (g - 80).unsigned_abs().min(160));
        for y in 0..h {
            data[(y * w + x) as usize] = bg
        }
        for (k, (top, bot, color)) in shapes.iter().enumerate() {
            let a = spline(top, x, w) * h / 1000;
            let b = spline(bot, x, w) * h / 1000;
            if b <= a {
                continue;
            }
            let tint = if *color == jade {
                mix(blue, jade, (g * 2).min(256) as u32)
            } else {
                *color
            };
            let rim = if *color == jade { pearl } else { 0x98cfff };
            let fade = if k == 0 {
                (g - 45).clamp(0, 205)
            } else {
                (144 + (g - 110).abs() * 2).min(250)
            };
            for y in a.max(0)..b.min(h) {
                let f = (y - a) * 512 / (b - a);
                let edge = f.min(512 - f);
                let band = match k % 3 {
                    0 => (f - 105).abs(),
                    1 => (f - 425).abs(),
                    _ => (f - 238).abs(),
                };
                let strength = (265 - edge / 3 - band / 3).clamp(28, 255);
                let mut col = mix(base, tint, strength as u32);
                let shine = ((30 - edge * 2).max(0) * 4 + (110 - band).max(0)).min(235);
                col = mix(col, rim, shine as u32);
                let p = &mut data[(y * w + x) as usize];
                *p = mix(*p, col, fade as u32);
            }
        }
    }
}
