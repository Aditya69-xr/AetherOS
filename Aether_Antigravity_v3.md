# Aether OS | Antigravity master prompt and architecture

Use this whole document as your project brief. Treat the adjacent Aether_Desktop_v3.html as a visual reference only. Start in a dedicated project folder. The owner is a first-semester AIML student using Windows. Write code and documentation in English and explain milestone results in short, beginner-friendly Hinglish.

## Assignment for the first session

Act as the lead operating systems engineer. Design the system described below, then implement only M0 and M1 in this session. Create a working repository and run every available check. Do not replace OS development with a webpage, Electron application, Linux distribution, or host process drawing a fake boot screen. Do not claim the kernel boots until you have a guest serial log. Preserve existing user files. When a real dependency is unavailable, complete all independent work and clearly separate verified outcomes from pending ones.

The goal is an original Rust-first x86-64 operating system that boots inside a normal minimisable QEMU window on Windows. No localhost server, guest internet, administrator access or changes to the laptop boot settings are required by the design. The laptop remains the host. The virtual machine is the computer under test. Nothing continues computing when the laptop is powered off.

### Constraints

- Write new kernel, drivers, services, applications and host tools in Rust. Use tiny amounts of inline x86-64 assembly only for CPU operations without a suitable safe abstraction. No project-authored C or C++. Third-party QEMU, firmware and host utilities have independent implementations. Inventory their licences. Do not promise a completely C-free dependency chain.
- Target one virtual CPU, 256 MiB RAM, QEMU PC machine with TCG, BIOS boot for M1 and a standard VGA framebuffer. Native UEFI is a later, separate target. Keep CPU-specific logic in arch/x86_64. Avoid nested virtualization requirements.
- Use Rust no_std and no_main in the kernel, ordinary Rust std on the host. Prefer a stable kernel subset, with a compatible pinned nightly for the image build. Use the rust-osdev bootloader and matching bootloader_api 0.11.x, checked against the same release's example. Select an actual tested date and versions after probing. Commit Cargo.lock and rust-toolchain.toml. Never invent passing version numbers.
- No physical disks, raw device paths, USB passthrough, port forwarding, shared host folders, boot manager edits, dual boot, partition changes, host services or automated installation to hardware. Use only generated virtual files inside the project. Do not change global Rust defaults. Only install missing software with user authorisation.
- No proprietary branding, Windows icons, copied Linux desktop themes, Google binaries, telemetry, credentials, cloud accounts or AI inference in the kernel. Document all external fonts and libraries. Prefer a small licensed bitmap font for first boot.

## M0 | Reproducible host setup

1. Inspect the folder and any existing instructions. Record the actual shell, host architecture, rustup, rustc, cargo, target list, linker and QEMU version. Check PATH and the normal Program Files QEMU directory. If Rust reports access denied, report that exact error. Never reset ownership, delete a toolchain or silently switch to a global install.
2. Establish a workspace with kernel, crates/framebuffer, crates/boot-log, xtask, scripts, tests and docs. Create only packages that have working code or tests. Keep later services in architecture docs until needed. Keep output in target/aether and ignore large files, logs and disk images in Git.
3. Provide a simple Windows entry point with these commands after setup. Paths must work with spaces. Start external processes with real argument lists. Never pass user paths by constructing a shell string.

    .\dev.ps1 doctor
    .\dev.ps1 test
    .\dev.ps1 build
    .\dev.ps1 run
    .\dev.ps1 smoke

4. Make doctor read-only. Document exact missing components and setup commands. Check x86_64-unknown-none, rust-src and llvm-tools-preview for the pinned toolchain as required. Keep host builds separate from the bare-metal target. Avoid a workspace-wide default target that breaks host tools.
5. Use an explicit two-stage build. Build the kernel ELF for x86_64-unknown-none. Give its path to a host-side Rust xtask using bootloader::BiosBoot to create a raw image. Verify APIs against the pinned version. Do not require unstable Cargo artifact dependencies unless using the matching documented recipe. Never run nested cargo in a build script that locks the same build directory.
6. Document development in README.md, docs/architecture.md, docs/boot.md, docs/desktop.md, docs/testing.md and docs/decisions.md. Include one diagram and a troubleshooting table. Keep a record of why each major decision was taken, its cost and when it should be reconsidered.

## M1 | First real kernel boot

Boot sequence: virtual BIOS → Rust bootloader → ELF entry with BootInfo → serial output → validated framebuffer → text and colour bars → idle.

- Enter using bootloader_api::entry_point! and the matching BootInfo contract. Use panic abort. No heap, filesystem, networking, multitasking or enabled hardware interrupts required. Initialise COM1 early, bounded waits only. A panic must use a minimal non-recursive logger and halt. Never wait forever on a held print lock.
- Require a usable framebuffer. Check width, height, row stride in pixels, bytes per pixel, actual buffer length and pixel format. Use checked arithmetic throughout. Handle RGB and BGR explicitly. Handle unsupported modes with a clear serial error. Never assume contiguous rows or hard-code one resolution. Never alias a mutable framebuffer.
- Draw a dark navy background, a short mint line, white bitmap text reading AETHER OS, then kernel version, actual resolution and a short status line. The first frame must be drawn by the guest. Display only measurements actually obtained. End in an idle halt loop with an explicit interrupt policy.
- Emit these serial lines from the guest only, in order. Log BOOT_ENTRY, SERIAL_OK, FRAMEBUFFER_OK with dimensions, then AETHER_READY after rendering. On failure print AETHER_FAIL with a reason and omit READY.
- Use QEMU with -machine pc -accel tcg -smp 1 -m 256M -vga std -nic none -no-reboot -no-shutdown -monitor none and a generated -drive file=...,format=raw,if=ide in ephemeral snapshot mode. Send serial to a fresh local log file. Confirm the actual display backends with -display help. Choose an available graphical backend for run. Support a normal resizable window, never force fullscreen. Request 1024 by 768 where supported but accept the mode provided. Use -display none for smoke, keeping VGA enabled. Never mix serial debug output and monitor commands.
- Smoke must start a new guest, check fresh serial markers in sequence with a configurable timeout, reject any panic, handle premature exits and stop only its own QEMU process. Nonzero exit on errors. Repeat a cold boot twice. No green result based only on an image file existing. If available, capture a real guest screenshot using a separate, local monitor in a test-only mode.
- Host tests must cover nontrivial stride, BGR vs RGB, last valid pixel, undersized buffers, overflow, clipping, unsupported formats and a panic or missing READY log. Keep core routines testable against ordinary byte buffers. Test builds in a directory with spaces. Run formatting and lint checks for appropriate targets.
- Finish with exact run commands, test results, actual changed files, serial evidence, unresolved problems and the next smallest step. Stop after M1. Do not begin implementing the later roadmap automatically.

## Architecture beyond M1

Adopt a modular monolithic kernel for the first usable version. Start with drivers compiled into the kernel and explicit internal interfaces. Once processes and IPC work, move policy, the compositor and applications into user space. Do not describe this design as a microkernel. Keep application failures out of kernel privilege wherever possible.

| Layer | Owns | Boundary |
| --- | --- | --- |
| Hardware adaptation | CPU registers, I/O ports, traps, page tables | Architecture-specific unsafe blocks |
| Kernel core | Memory, threads, scheduling, handles, time, system calls | Typed internal APIs, checked user inputs |
| Device subsystem | Virtual block device, keyboard, pointer, display | Device traits, bounded queues, explicit ownership |
| System services | Files, sessions, settings, permissions, logging | Versioned messages and resource handles |
| Compositor | Surfaces, clipping, input focus, display scale | Validated buffers and input events |
| Desktop shell | Dock, search, workspaces, snapping, accessibility | Ordinary client, no raw hardware access |
| Applications | Notes, Files, Settings, terminal | User-space SDK with limited privileges |

### Implementation order and acceptance checks

| Milestone | Implement | Pass when |
| --- | --- | --- |
| M2 | Boot memory map, reserved ranges, frame allocator, mapping, heap | No reserved page allocated, allocation failures are handled and double frees detected in tests |
| M3 | GDT, TSS, IDT, separate double-fault stack, exceptions, PIC/PIT, PS/2 keyboard | Timer ticks, one key displays once, controlled fault yields a diagnostic |
| M4 | Single-core scheduling, context switches, ring 3, ELF loader, minimal syscall ABI | Two isolated processes run and a failed user process leaves the other responsive |
| M5 | Handles, bounded IPC, user-space init, virtual filesystem, read-only initramfs | Init starts an app, denied handles fail cleanly, no arbitrary kernel pointer exposure |
| M6 | Virtual block driver, separate disposable data disk, persistent files | Notes survive shutdown and re-launch, interrupted writes recover to a valid generation |
| M7 | Pointer, software compositor, input focus, client surfaces, window controls | Two app windows can overlap, resize, tile and switch focus with mouse and keyboard |
| M8 | Workspace sessions, Notes, Files, launcher, settings | Save Study, switch to Build, restart and recover the correct documents and window positions |
| M9 | Networking experiments, package format, update rollback, compatibility research | Explicitly enabled networking stays separate from default offline tests |
| M10 | UEFI lab build and hardware readiness review | UEFI boots in a VM and the hardware checklist is independently reviewed before any physical boot |

### Kernel engineering rules

- Track physical and virtual addresses with distinct types. Reserve firmware, kernel, stack, page tables and framebuffer memory. Use guard pages and non-executable mappings where supported. Do not assume physical memory is directly accessible.
- Begin with a simple round-robin scheduler. Keep interrupt handlers bounded, defer expensive work to queues and document lock order. Track stack sizes and save all required CPU state. Add multiple CPUs only after single-core behaviour is reliable.
- Expose a small, explicitly versioned syscall contract. Validate user pointers, lengths and arithmetic. Keep per-process handle tables with rights, generation numbers and revocation. No reliance on an unstable Rust ABI across process boundaries. A documented machine calling convention does not require writing C.
- Confine unsafe code to narrow, reviewed modules. Explain safety invariants beside each block. Deny unsafe operations in unsafe functions unless scoped explicitly. Never trust a device length, filesystem entry or client surface size.
- Test recovery on disposable images only. Keep the boot image replaceable and the data image separate. Start with a deliberately limited file format, version records and a documented recovery path. System updates must not overwrite the only working image.
- Run deterministic host tests first, then emulator integration tests. Publish measured boot times, memory usage, frame times and supported devices. Never invent a comparison against Windows or Linux.

## Desktop design | Resume by task

Design for a student switching between a lab, lecture and development project on one small screen. Use familiar Windows-style window controls and snapping, plus Linux-style workspaces and keyboard navigation. The idea to test is whether a workspace can reopen sensibly even on a different screen size.

- V3 uses a top strip with named workspaces, Memory, Tile and clock. Use a narrow left launcher and an optional right budget panel. Collapse the panel at 960 px or less. Keep keyboard navigation and a reduced-motion option. Render without mandatory blur or GPU acceleration. Shortcuts Alt + 1/2/3 switch workspaces. Do not import browser mock values as real telemetry.
- Study contains Notes, Build a terminal and Focus a distraction-free view. Group processes by workspace. Mark shared services separately so they are never counted twice or terminated for closing one workspace.
- Park is a later M8 user-space protocol. Ask participants to prepare, report unsaved work and veto if a job or unsupported process is running. Write versioned app records, flush and atomically commit a manifest. Only then release consenting processes. On disk-full or interrupted write preserve live work and the previous known-good manifest. Resume lazily, checking document permissions. Test a failed save and two restarts. A terminal command must never auto-run. Closing a workspace is not a full VM snapshot.
- Display private resident pages, shared overhead, reclaimable cache, available RAM and real before/after deltas. Mark estimates. Test the same notes and file-manager task in QEMU with 1024 and 2048 MiB RAM after M8. Provisional goals: idle non-reclaimable memory under 384 MiB after 60 seconds, basic task under 768 MiB on the 1 GiB profile, no swap dependency. Measure inside the guest, record host overhead separately. Repeat 5 times and report median and worst case. Do not promise modern browsing or AI within this budget.
- Target 20 GB minimum disk, 32 GB recommended and 40 GB with extra data. Cap the base system including native starter apps at 4 GB. Reserve 4 GB for one rollback image, 2 GB for staging, 1 GB for bounded caches and logs, 1 GB for metadata and headroom. Leave about 8 GB for documents on the smallest profile. Show download, installed and rollback sizes before update. Block unsafe updates when space is inadequate. Keep extra language packs, AI weights and development kits optional.
- Save application ID, document reference, workspace ID, normalised window rectangle, tile group, stacking order and optional app state version. Save only references the user can still access. Never store tokens or passwords. Validate on restore. Clamp windows to the new screen and stack them when the display is too small. Preserve the last known good layout if a new record is incomplete.
- Restore documents and layout, not arbitrary process memory. Missing applications should produce an explanatory placeholder. Never rerun terminal commands during restoration. Provide a clear delete-session control.
- Validate with five students. Compare time to resume a task after restart against manually reopening the same files. Track lost windows, broken references and accidental data loss. If it does not help, simplify it.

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

