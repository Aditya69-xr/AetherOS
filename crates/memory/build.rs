//! Pack only the explicit read-only system files. Emit checked ranges alongside
//! the image, so no guest-provided lengths, paths or offsets need parsing.
use std::{env, fs, path::PathBuf};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut image = Vec::new();
    let mut entries = String::from("const INDEX:&[(&str,usize,usize)] = &[");
    for name in ["boot.txt", "guide.txt", "storage.txt"] {
        let path = format!("../../system/{name}");
        println!("cargo:rerun-if-changed={path}");
        let text = fs::read_to_string(path).unwrap();
        assert!(text.len() <= 4096 && text.bytes().all(|b| b == 10 || (32..127).contains(&b)));
        let start = image.len();
        image.extend_from_slice(text.as_bytes());
        entries.push_str(&format!("(\"/system/{name}\",{start},{}),", image.len()));
    }
    entries.push_str("];");
    fs::write(out.join("initramfs.bin"), image).unwrap();
    fs::write(out.join("index.rs"), entries).unwrap();
}
