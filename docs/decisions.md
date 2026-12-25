# Engineering decisions

| Choice | Reason | Cost and point to revisit |
| --- | --- | --- |
| Windows GNU nightly pinned by date | Build the guest and host tools without a Visual Studio installation. Supply the LLVM import library tool from the same distribution. | Nightly and LLVM downloads are substantial. Retest the BIOS stages, two cold boots and the frame before updating. |
| Separate guest ELF and host image build | Each target gets its correct standard library and linker. Allow independent temporary targets for the bootloader's nested Cargo commands. | More build steps. Revisit when a stable artifact dependency workflow covers the same targets. |
| Release path trimming inherited through Cargo | Embedded absolute source paths made BIOS binaries depend on the checkout directory. The same release built in two different directories now matches. | Debugger path mapping may be necessary. Keep per-build mapping files local. |
| One TCG CPU, 256 MiB, BIOS and standard VGA | Runs under Windows without hardware virtualisation, boot changes or elevation. | Emulation timing includes host overhead. UEFI is a separate future task. |
| No heap, no enabled IRQs, bounded UART | Keep first boot deterministic. On a panic the logger never waits for a held lock. | No input or running tasks. Replace the halt policy only when interrupts and exception handlers are ready. |
| Snapshot disk with a fixed project path | A failed guest cannot overwrite the base image through ordinary guest writes. | Changes disappear on exit. Design and test separate storage for M6. |
| Private test monitor, independent serial log | Observe actual pixels, CPU halt and interrupt flags without opening a socket. | CPU register output depends on QEMU's x86 monitor format. Retest after QEMU upgrades. |

## Roadmap notes

## What persistence means

Minimising QEMU leaves the VM running while the host is awake. Host sleep pauses execution. Shutdown ends execution. Persistent virtual disk writes preserve files after clean shutdown. A compatible, explicitly saved VM snapshot can preserve machine state. These are separate features. M1 is stateless. For later experiments, test QEMU savevm/loadvm with compatible writable qcow2 storage, supported devices and a consistent QEMU configuration. Do not rely on temporary -snapshot writes for persistence. Never promise recovery of unsaved work after sudden power loss.

## Browser, compatibility and eventual switch

Google Chrome does not provide a native Aether binary. Build the browser-shaped launcher only when it has an honest unavailable state. Initially use Chrome on the Windows host separately. Longer term evaluate a supported Linux guest or a Chromium port as distinct projects. A port requires process isolation, graphics, fonts, input, storage, networking, TLS and a maintained sandbox. Chromium and Google Chrome are different products. Do not bundle proprietary binaries or disable browser isolation. Treat Windows applications as unsupported until independently demonstrated.

Before any physical hardware experiment require a new explicit decision, backups, a recovery path, tested UEFI boot, documented firmware limitations, display, input, storage, ACPI, thermal and power management support. First physical target should be spare test hardware. A VM success does not establish daily-driver readiness.

## Primary references

- https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html
- https://docs.rs/crate/bootloader/0.11.17
- https://github.com/rust-osdev/bootloader
- https://www.qemu.org/docs/master/system/monitor.html
- https://www.qemu.org/docs/master/system/images.html
- https://support.google.com/chrome/answer/95346
