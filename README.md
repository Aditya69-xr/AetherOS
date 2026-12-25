# Aether OS | Rust first boot

Open this folder in Antigravity. On the original Windows machine double-click Start-Antigravity.cmd to request a new IDE agent session with the brief. If you use the separate desktop app, open this folder and paste the instruction in HANDOFF.txt. The CLI returning 0 does not verify an agent reply. Avoid starting two agents on the same files.

## Current scope

The architecture and desktop requirements live in Aether_Antigravity_v3.md. Aether_Desktop_v3.html is a browser mockup only. The actual guest sources are kernel/src/main.rs and crates/framebuffer/src/lib.rs. BIOS image creation lives in xtask. The first boot is stateless and halts after painting a status screen. The virtual disk is a project file. Do not point the launcher at a physical disk.

## Windows development

Build-Aether.cmd starts setup.ps1. It installs missing dependencies, builds, checks two separate headless QEMU boots and opens the virtual display only after both pass. Windows may require elevation for QEMU. No global toolchain override is set. Rustup installations use a local .tools folder and the GNU host target to avoid requiring Visual Studio. Both host and guest still need access to the relevant package downloads during initial setup.

    ./setup.ps1 -Headless

After setup the individual commands are available from PowerShell.

    ./dev.ps1 doctor
    ./dev.ps1 check

Check runs synthetic serial fixtures only. After a successful build pin the verified dated nightly and retain Cargo.lock. The default nightly has not been validated yet.

    ./dev.ps1 test
    ./dev.ps1 build
    ./dev.ps1 smoke
    ./dev.ps1 run

The smoke command builds and runs two independent cold boots, without a display. The run command opens a QEMU window. If Rustup is inaccessible, report the exact path and use a normal user shell with a writable toolchain directory. If firmware fails to find a display, check the QEMU VGA and BIOS packages. For timeouts inspect target/aether/*.log. No log means no verified boot.

## Boot contract

Virtual BIOS -> bootloader 0.11.17 -> no_std entry -> COM1 -> checked framebuffer -> READY -> halt. No interrupts, networking, host shares, real disks or installed services. Both audio and networking are outside this milestone. The kernel uses original 5 x 7 glyphs.
