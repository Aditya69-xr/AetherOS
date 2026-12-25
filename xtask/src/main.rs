use std::path::Path;
fn main() {
    let elf = Path::new("target/x86_64-unknown-none/release/kernel");
    assert!(elf.is_file(), "Build the kernel first");
    std::fs::create_dir_all("target/aether").unwrap();
    bootloader::BiosBoot::new(elf)
        .create_disk_image(Path::new("target/aether/aether.img"))
        .expect("BIOS image creation failed");
}
