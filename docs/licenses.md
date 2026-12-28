# Third-party inventory

Aether uses Rust, assembly and the ring package's C and assembly backends. Zig 0.14.1 supplies the C compiler for the freestanding TLS target. The compiler, emulator and virtual firmware have separate implementations and licences. No host software or firmware installation is included in the source tree.

| Component | Role and licence reference |
| --- | --- |
| Rustup 1.29.3, compiler, Cargo and Rust libraries | Project toolchain and bare-metal core. See [Rust licences](https://www.rust-lang.org/policies/licenses) for the MIT and Apache 2.0 terms and exceptions. |
| LLVM 23.1.8, LLD, llvm-ar and its dlltool mode | Linker and import library tools. [Apache 2.0 with LLVM exceptions](https://llvm.org/LICENSE.txt). |
| rust-osdev bootloader 0.11.17, API and BIOS stages | [Release and build instructions](https://docs.rs/crate/bootloader/0.11.17). The crates declare MIT or Apache 2.0. |
| Native internet preview | See [native dependencies](native-internet.md) and Cargo.lock. Includes rustls, ring 0.17.14, webpki-roots, smoltcp, httparse, serde-json-core and heapless. The optional EFI builder uses the rust-osdev bootloader UEFI feature. |
| QEMU 11.2.0 for Windows | [GPL version 2, with component-specific licences](https://www.qemu.org/docs/master/about/license.html). Setup extracts the verified [Windows package](https://qemu.weilnetz.de/w64/2026/qemu-w64-setup-20261218.exe) locally. |
| SeaBIOS and SeaVGABIOS | Virtual PC and display firmware supplied with QEMU. See the LGPLv3 notices for [POST](https://github.com/coreboot/seabios/blob/master/src/post.c) and [VGA](https://github.com/coreboot/seabios/blob/master/vgasrc/vgainit.c) and the individual upstream files. |
| 7-Zip | Existing Windows extractor. See the [7-Zip licensing notes](https://www.7-zip.org/license.txt) for LGPL, BSD and unRAR terms. |
| Windows PowerShell and curl | Host command shell and HTTPS downloads. Supplied separately by Windows. See the [curl licence](https://curl.se/docs/copyright.html). |

## Fonts and artwork

The early splash uses the original bitmap alphabet. The desktop bundles [Lato Regular and Bold](https://github.com/google/fonts/tree/main/ofl/lato) by Łukasz Dziedzic under [SIL Open Font License 1.1](../crates/desktop/assets/OFL.txt). The host build uses fontdue 0.9.3 to rasterise the US ASCII subset. The guest renders those glyphs from the compiled atlas. The Aether mark, icons, and the three wallpapers are drawn in Rust.

Terminal text uses [JetBrains Mono Regular](https://github.com/JetBrains/JetBrainsMono) under the [SIL Open Font License 1.1](../crates/desktop/assets/JetBrainsMono-OFL.txt). The bundled TTF SHA-256 is `E6FD0D7E91550B3ED2B735D4312474362C4716EDC4FC0577A0F61ED782D5AED1`. The same host rasterizer generates the terminal atlas.

The kernel uses [x86_64](https://docs.rs/crate/x86_64/0.15.5) for architecture support and [linked_list_allocator](https://docs.rs/crate/linked_list_allocator/0.10.6) for its fixed heap. Both packages offer MIT and Apache 2.0 terms. See the manifest inventory below.

The external bootloader dependency tree includes `noto-sans-mono-bitmap` 0.1.6 and 0.2.0. The crate code is MIT. The [underlying Noto Sans Mono typeface](https://github.com/google/fonts/tree/main/ofl/notosansmono) uses the SIL Open Font License. Bootloader framebuffer and serial logging are disabled in the image configuration. Earlier BIOS stages can still display startup messages.

See [the registry inventory](rust-packages.md) for the package versions and manifest declarations observed in the dedicated Cargo cache. This is a local development build. No distribution licence has been selected for the owner's code.
