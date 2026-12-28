use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=../crates/memory/src/document.rs");
    println!("cargo:rerun-if-changed=../crates/memory/src/text_tools.rs");
    for name in [
        "text_tools",
        "document",
        "worker",
        "router",
        "init",
        "diagnostic",
    ] {
        println!("cargo:rerun-if-changed=user/{name}.rs");
        println!("cargo:rerun-if-changed=user/worker.ld");
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("{name}.elf"));
        let status = Command::new(env::var_os("RUSTC").unwrap())
            .args([
                &format!("user/{name}.rs"),
                "-Copt-level=2",
                "-Ccode-model=large",
                "--edition=2021",
                "--target=x86_64-unknown-none",
                "-Cpanic=abort",
                "-Crelocation-model=static",
                "-Clink-arg=-Tuser/worker.ld",
                "-Clink-arg=--build-id=none",
                "-Cstrip=symbols",
                "-o",
            ])
            .arg(out)
            .status()
            .expect("pinned Rust compiler");
        assert!(status.success(), "user worker link failed");
    }
}
