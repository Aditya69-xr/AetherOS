# Aether OS · first boot

Double-click **Run-Aether.cmd** to open the current build on Windows. A normal QEMU window should show the Aether mark, kernel version, actual screen dimensions and **READY**. You can resize, minimise and close it. The first launch on a new checkout runs setup.

## What READY means
The Rust kernel has taken control, initialised serial output, validated its display, drawn the frame and entered idle. The still screen is intentional. M1 has no keyboard or mouse input, desktop apps, file saving or network. Closing QEMU ends the guest. Your Windows installation remains the host.

The v3 HTML file is a design reference for future workspaces. The window launched above boots the x86-64 image from `target\aether\aether.img`. The VM has one virtual CPU and 256 MiB RAM. BIOS, software emulation and a disposable snapshot allow testing without changing boot settings.

## Build from source

Use a writable folder on 64-bit Windows with PowerShell 5.1 or later, curl and 7-Zip. An existing QEMU installation can replace the need for 7-Zip. Setup downloads missing components on first use. Allow several GB of free space for the local tools and build cache. Keep the extracted files together.

```powershell
Set-Location -LiteralPath 'C:\workspace\AetherOS'
.\dev.ps1 doctor
.\setup.ps1 -Headless
.\dev.ps1 launch
```

**Build-Aether.cmd** runs setup, tests and two independent boots before opening the window. **Run-Aether.cmd** reuses an existing image. Use `.\dev.ps1 run` after editing code to rebuild before opening the VM.

| Command | What it does |
| --- | --- |
| `.\dev.ps1 doctor` | Report tools, targets, components and display backends without installing anything |
| `.\dev.ps1 check` | Run the serial parser fixtures offline after setup |
| `.\dev.ps1 test` | Run the host tests and setup simulations |
| `.\dev.ps1 lint` | Check Rust formatting and both host and guest Clippy targets |
| `.\dev.ps1 build` | Build the ELF, then create the raw BIOS image |
| `.\dev.ps1 smoke -TimeoutSeconds 45` | Build and verify two new headless guests |
| `.\dev.ps1 capture` | Boot, verify the halted CPU and each RGB pixel, then save a PNG |
| `.\dev.ps1 soak -DurationSeconds 60` | Check the idle guest for a chosen interval, with before and after captures |

The pinned GNU toolchain, Cargo cache and extracted QEMU live under `.tools`. The scripts restore the caller's environment on exit. Run them directly instead of invoking unconfigured rustup proxies in this directory. The `rust-toolchain.toml` pin also applies to a manual `cargo` invocation, which can install Rust in the caller's own rustup home.

## Using the M1 backup

Extract the ZIP before opening the project. The backup includes the verified guest image, source, SHA-256 list and an evidence folder with serial logs, timing samples, test results and real guest captures. Rust and QEMU binaries stay out of the archive. On this laptop, the already configured checkout is the fastest way to run Aether.

To boot the packaged image directly on another Windows machine with QEMU on PATH, open PowerShell in the extracted AetherOS folder and run the command below. This uses the included disk in snapshot mode and sends COM1 to the terminal. Close the QEMU window to stop it.

```powershell
qemu-system-x86_64.exe -machine pc -accel tcg -smp 1 -m 256M -vga std -nic none -no-reboot -no-shutdown -monitor none -serial stdio -drive 'file=target/aether/aether.img,format=raw,if=ide,snapshot=on'
```

## Find your way around

- [Boot results and troubleshooting](docs/boot.md)
- [Tests and evidence](docs/testing.md)
- [Architecture and roadmap](docs/architecture.md)
- [Design decisions](docs/decisions.md)
- [Tools, libraries and font licences](docs/licenses.md)
- [Desktop concept](docs/desktop.md)
- [Handoff for the next session](docs/agent-status.md)

The smallest next step is M2 host tests for a physical memory map with holes, misaligned regions and reserved pages. The active build stops at M1. Keep all testing in QEMU and use only project-generated virtual images.
