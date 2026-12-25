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
        })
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
