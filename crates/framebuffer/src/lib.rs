#![no_std]
#![forbid(unsafe_code)]

mod font;
mod splash;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Rgb,
    Bgr,
    Unsupported,
}

pub struct Screen<'a> {
    buf: &'a mut [u8],
    width: usize,
    height: usize,
    pitch: usize,
    step: usize,
    format: Format,
    xrgb: bool,
}

impl<'a> Screen<'a> {
    pub fn new(
        buf: &'a mut [u8],
        width: usize,
        height: usize,
        stride: usize,
        step: usize,
        format: Format,
    ) -> Result<Self, &'static str> {
        if format == Format::Unsupported {
            return Err("unsupported pixel format");
        }
        if !matches!(step, 3 | 4) {
            return Err("unsupported pixel size");
        }
        if width == 0 || height == 0 || stride < width {
            return Err("bad dimensions or stride");
        }
        let pitch = stride.checked_mul(step).ok_or("pitch overflow")?;
        let required = pitch.checked_mul(height).ok_or("buffer size overflow")?;
        if required > buf.len() {
            return Err("short framebuffer");
        }
        Ok(Self {
            buf,
            width,
            height,
            pitch,
            step,
            format,
            xrgb: false,
        })
    }

    /// Only for VGA surfaces whose fourth byte is ignored by scanout.
    pub fn use_xrgb(&mut self) {
        self.xrgb = self.step == 4 && self.format == Format::Bgr;
    }

    pub fn pixel(&mut self, x: usize, y: usize, mut rgb: [u8; 3]) {
        if x >= self.width || y >= self.height {
            return;
        }
        // Construction proves y*pitch + x*step + 3 <= pitch*height <= buf.len().
        let start = y * self.pitch + x * self.step;
        if self.format == Format::Bgr {
            rgb.reverse();
        }
        self.buf[start..start + 3].copy_from_slice(&rgb);
    }

    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, rgb: [u8; 3]) {
        for row in y..y.saturating_add(h).min(self.height) {
            for col in x..x.saturating_add(w).min(self.width) {
                self.pixel(col, row, rgb);
            }
        }
    }
}

#[cfg(test)]
mod tests;
impl Screen<'_> {
    /// Copy only the changed pixels, preserving row padding and reserved bytes.
    pub fn update_area(&mut self, image: &[u32], x: usize, y: usize, w: usize, h: usize) {
        if image.len() != self.width * self.height || x >= self.width || y >= self.height {
            return;
        }
        let end = x.saturating_add(w).min(self.width);
        for line in y..y.saturating_add(h).min(self.height) {
            let src = &image[line * self.width + x..line * self.width + end];
            let start = line * self.pitch + x * self.step;
            let dest = &mut self.buf[start..start + src.len() * self.step];
            if self.xrgb {
                for (pixel, out) in src.iter().zip(dest.as_chunks_mut::<4>().0) {
                    *out = pixel.to_le_bytes();
                }
            } else if self.step == 4 && self.format == Format::Bgr {
                for (p, d) in src.iter().zip(dest.as_chunks_mut::<4>().0) {
                    d[..3].copy_from_slice(&p.to_le_bytes()[..3])
                }
            } else {
                for (p, d) in src.iter().zip(dest.chunks_exact_mut(self.step)) {
                    let [b, g, r, _] = p.to_le_bytes();
                    d[..3].copy_from_slice(&if self.format == Format::Bgr {
                        [b, g, r]
                    } else {
                        [r, g, b]
                    });
                }
            }
        }
    }
    pub fn update_clock(&mut self, image: &[u32]) {
        if self.width * self.height != image.len() {
            return;
        }
        for y in 14..38.min(self.height) {
            for x in self.width.saturating_sub(85)..self.width {
                let [b, g, r, _] = image[y * self.width + x].to_le_bytes();
                self.pixel(x, y, [r, g, b]);
            }
        }
    }
    // Copy the back buffer on damage. Cursor movement alone only touches
    // its old and new bounds. The back buffer never contains the pointer.
    pub fn present(&mut self, image: &[u32], old: Option<(usize, usize)>, pos: (usize, usize)) {
        if self.width * self.height != image.len() {
            return;
        }
        if old.is_none() && self.xrgb {
            self.update_area(image, 0, 0, self.width, self.height);
        } else if old.is_none() && self.format == Format::Bgr && self.step == 4 {
            for (src, row) in image
                .chunks_exact(self.width)
                .zip(self.buf.chunks_exact_mut(self.pitch))
            {
                for (rgb, dest) in src.iter().zip(row.as_chunks_mut::<4>().0) {
                    let [b, g, r, _] = rgb.to_le_bytes();
                    dest[0] = b;
                    dest[1] = g;
                    dest[2] = r;
                }
            }
        } else {
            let (left, top, w, h) = match old {
                Some((x, y)) => (x, y, 17, 24),
                None => (0, 0, self.width, self.height),
            };
            for y in top..top.saturating_add(h).min(self.height) {
                for x in left..left.saturating_add(w).min(self.width) {
                    let [b, g, r, _] = image[y * self.width + x].to_le_bytes();
                    self.pixel(x, y, [r, g, b]);
                }
            }
        }
        let (px, py) = pos;
        if px >= self.width || py >= self.height {
            return;
        }
        for (y, row) in [
            "#",
            "##",
            "#o#",
            "#oo#",
            "#ooo#",
            "#oooo#",
            "#ooooo#",
            "#oooooo#",
            "#ooooooo#",
            "#oooooooo#",
            "#ooooooooo#",
            "#oooooooooo#",
            "#ooooooooooo#",
            "#oooooooooooo#",
            "#ooooooooooooo#",
            "#oooooooooooooo#",
            "#oooooo##########",
            "#ooo#ooo#",
            "#oo##ooo#",
            "#o#  #ooo#",
            "##   #ooo#",
            "#     #ooo#",
            "      #oo#",
            "       ##",
        ]
        .iter()
        .enumerate()
        {
            for (x, ch) in row.bytes().enumerate() {
                if ch != b' ' {
                    self.pixel(
                        px + x,
                        py + y,
                        if ch == b'#' {
                            [5, 16, 22]
                        } else {
                            [247, 255, 255]
                        },
                    )
                }
            }
        }
    }
}
