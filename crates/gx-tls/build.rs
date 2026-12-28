// ring 0.17.14 omits its ELF assembly list for target_os="none".
// Use the upstream pregenerated x86-64 ELF sources without modifying them.
fn main() {
    println!("cargo:rerun-if-env-changed=AETHER_RING");
    if std::env::var("TARGET").unwrap() != "aether-tls" {
        return;
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("AETHER_RING").expect("use scripts/build-internet.ps1"),
    );
    let dir = root.join("pregenerated");
    let mut build = cc::Build::new();
    build.include(root.join("include")).include(&dir);
    for name in [
        "aes-gcm-avx2-x86_64",
        "aesni-gcm-x86_64",
        "aesni-x86_64",
        "chacha-x86_64",
        "chacha20_poly1305_x86_64",
        "ghash-x86_64",
        "p256-x86_64-asm",
        "sha256-x86_64",
        "sha512-x86_64",
        "vpaes-x86_64",
        "x86_64-mont",
        "x86_64-mont5",
    ] {
        let path = dir.join(format!("{name}-elf.S"));
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }
    build.compile("ring_freestanding_elf");
}
