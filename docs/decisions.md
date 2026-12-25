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

