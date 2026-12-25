use crate::{font::glyph, Screen};
use core::fmt::{self, Write};

type Color = [u8; 3];
const WHITE: Color = [237, 248, 255];
const MINT: Color = [141, 228, 202];
const BLUE: Color = [124, 164, 246];
const SUBTLE: Color = [164, 193, 207];

// Fixed storage for version and dimensions. No heap or allocation in the guest.
struct Line {
    bytes: [u8; 48],
    used: usize,
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.used.checked_add(s.len()).ok_or(fmt::Error)?;
        self.bytes
            .get_mut(self.used..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.used = end;
        Ok(())
    }
}

impl Screen<'_> {
    /// Draw one complete frame, using the actual dimensions negotiated at boot.
    pub fn splash(&mut self, version: &str) -> Result<(), &'static str> {
        // Bound the fixed-point geometry as well as enforcing legible minimums.
        if !(360..=16384).contains(&self.width) || !(180..=16384).contains(&self.height) {
            return Err("unsupported resolution");
        }
        let mut info = Line {
            bytes: [0; 48],
            used: 0,
        };
        write!(
            info,
            "KERNEL {}  /  {} X {}",
            version, self.width, self.height
        )
        .map_err(|_| "version too long")?;
        let unit = (self.height / 110).min(self.width / 76).clamp(1, 10);
        let small = (unit / 3).max(1).min((self.width - 24) / (info.used * 6));
        let middle = self.width / 2;
        let top = (self.height - 56 * unit) / 2;
        self.background();
        self.mark(middle + unit, top, unit);
        self.label(b"AETHER OS", top + 26 * unit, unit, WHITE);
        self.rect(
            middle - 6 * unit,
            top + 37 * unit,
            8 * unit,
            (unit / 2).max(1),
            MINT,
        );
        self.rect(
            middle + 2 * unit,
            top + 37 * unit,
            4 * unit,
            (unit / 2).max(1),
            BLUE,
        );
        self.label(&info.bytes[..info.used], top + 41 * unit, small, SUBTLE);
        self.label(b"READY", top + 50 * unit, small, MINT);
        Ok(())
    }

    fn label(&mut self, bytes: &[u8], y: usize, scale: usize, color: Color) {
        let advance = 6 * scale;
        let mut x = (self.width - (bytes.len() * advance - scale)) / 2;
        for &ch in bytes {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for bit in 0..5 {
                    if bits & (16 >> bit) != 0 {
                        self.rect(x + bit * scale, y + row * scale, scale, scale, color);
                    }
                }
            }
            x += advance;
        }
    }

    // Two slanted strokes with a cutout, based on the project's Aether launcher mark.
    fn mark(&mut self, mid: usize, top: usize, u: usize) {
        for y in 0..19 * u {
            let left = mid + u - y / 2;
            let right = mid + u + y / 2;
            self.rect(left - 4 * u, top + y, 4 * u, 1, MINT);
            if y >= 4 * u {
                let start = if y >= 15 * u {
                    mid + (19 * u - y) / 2
                } else {
                    right - 4 * u
                };
                self.rect(start, top + y, right - start, 1, BLUE);
            }
        }
    }

    fn background(&mut self) {
        for y in 0..self.height {
            let t = (y * 10 / self.height) as u8;
            self.rect(0, y, self.width, 1, [9, 19 + t, 29 + t]);
        }
        // Fine contour lines echo the desktop wallpaper. Only integer arithmetic
        // is used, so the kernel does not depend on floating-point CPU state.
        for x in 0..self.width {
            let t = (x * 8192 / self.width) as i64;
            for n in 0..30 {
                let a = curve(t, [720 + 9 * n, 1180 + 3 * n, 710 + 5 * n, 954 + 6 * n]);
                let b = curve(t, [1020 + 5 * n, 820 + 4 * n, 1170 + 5 * n, 700 + 9 * n]);
                let fade = (30 - n) as u8;
                let sea = [12 + fade / 2, 34 + fade * 2, 46 + fade * 2];
                let sky = [16 + fade / 2, 31 + fade, 50 + fade * 2];
                self.pixel(x, a as usize * self.height / 256000, sea);
                self.pixel(x, b as usize * self.height / 256000, sky);
            }
        }
    }
}

// Control points are in thousandths, with t in 0..=8192. Retain eight fractional bits.
fn curve(t: i64, [a, b, c, d]: [i64; 4]) -> i64 {
    let s = 8192 - t;
    (s * s * s * a + 3 * s * s * t * b + 3 * s * t * t * c + t * t * t * d) >> 31
}
