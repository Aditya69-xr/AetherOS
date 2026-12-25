# Third-party inventory

The Aether kernel, renderer and host utilities in this repository are Rust. The compiler, emulator and virtual firmware have separate implementations and licences. No host software or firmware installation is included in the source tree.

| Component | Role and licence reference |
| --- | --- |
| Rustup 1.29.3, compiler, Cargo and Rust libraries | Project toolchain and bare-metal core. See [Rust licences](https://www.rust-lang.org/policies/licenses) for the MIT and Apache 2.0 terms and exceptions. |
| LLVM 23.1.8, LLD, llvm-ar and its dlltool mode | Linker and import library tools. [Apache 2.0 with LLVM exceptions](https://llvm.org/LICENSE.txt). |
| rust-osdev bootloader 0.11.17, API and BIOS stages | [Release and build instructions](https://docs.rs/crate/bootloader/0.11.17). The crates declare MIT or Apache 2.0. |
| QEMU 11.2.0 for Windows | [GPL version 2, with component-specific licences](https://www.qemu.org/docs/master/about/license.html). Setup extracts the verified [Windows package](https://qemu.weilnetz.de/w64/2026/qemu-w64-setup-20261218.exe) locally. |
| SeaBIOS and SeaVGABIOS | Virtual PC and display firmware supplied with QEMU. See the LGPLv3 notices for [POST](https://github.com/coreboot/seabios/blob/master/src/post.c) and [VGA](https://github.com/coreboot/seabios/blob/master/vgasrc/vgainit.c) and the individual upstream files. |
| 7-Zip | Existing Windows extractor. See the [7-Zip licensing notes](https://www.7-zip.org/license.txt) for LGPL, BSD and unRAR terms. |
| Windows PowerShell and curl | Host command shell and HTTPS downloads. Supplied separately by Windows. See the [curl licence](https://curl.se/docs/copyright.html). |

## Fonts and artwork

Aether's kernel uses the project's original 5×7 bitmap alphabet with additional glyphs for the status text. The mark and contour lines are drawn using integer arithmetic, based on the owner's v3 visual reference. No external image or font is loaded by the kernel.

The external bootloader dependency tree includes `noto-sans-mono-bitmap` 0.1.6 and 0.2.0. The crate code is MIT. The [underlying Noto Sans Mono typeface](https://github.com/google/fonts/tree/main/ofl/notosansmono) uses the SIL Open Font License. Bootloader framebuffer and serial logging are disabled in the image configuration. Earlier BIOS stages can still display startup messages.

See [the registry inventory](rust-packages.md) for the package versions and manifest declarations observed in the dedicated Cargo cache. This is a local development build. No distribution licence has been selected for the owner's code.
