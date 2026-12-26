use fontdue::{Font, FontSettings};
use std::{env, fs, path::PathBuf};

// Rasterise once on the host. The guest needs no file access or floating point.
fn main() {
    println!("cargo:rerun-if-changed=assets");
    let load =
        |file: &str| Font::from_bytes(fs::read(file).unwrap(), FontSettings::default()).unwrap();
    let regular = load("assets/Lato-Regular.ttf");
    let bold = load("assets/Lato-Bold.ttf");
    let mono = load("assets/JetBrainsMono-Regular.ttf");
    let mut index = Vec::new();
    let mut pixels = Vec::new();
    for (font, size) in [
        (&regular, 13.),
        (&bold, 14.),
        (&regular, 16.),
        (&bold, 18.),
        (&bold, 25.),
        (&bold, 36.),
        (&mono, 19.),
        (&mono, 15.),
        (&regular, 19.),
        (&bold, 21.),
    ] {
        for b in 32u8..=126 {
            let (m, p) = font.rasterize(b as char, size);
            index.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
            index.extend_from_slice(&[
                m.width as u8,
                m.height as u8,
                m.xmin as i8 as u8,
                (size as i32 - m.height as i32 - m.ymin) as i8 as u8,
                m.advance_width.round() as u8,
            ]);
            pixels.extend_from_slice(&p);
        }
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("metrics"), index).unwrap();
    fs::write(dir.join("pixels"), pixels).unwrap();
}
