# Desktop boot records

See [version 0.7](release-07.md) for current test evidence. The earlier profiles and release hashes below apply to their original images only.

## Desktop boot record Â· 0.3.0

Verified on 25 December 2026 using Windows x86-64, Rust 1.103.0-nightly (33686a574), LLVM 23.1.8 and QEMU 11.2.0. The BIOS image is 2,589,696 bytes. SHA-256 is `A2221179098F362033BC1E73F001165849DABDAFE63AFBC3A56D39D4EA481058`. The machine uses TCG, one CPU, 256 MiB RAM, VGA and no network.

### Evidence from the release run

```text
BOOT_ENTRY
SERIAL_OK
FRAMEBUFFER_OK 1280x720
MEMORY_OK 262270976 237047808
IRQ_OK breakpoint=1 timer=3 ps2=2
NOTES_OK disk
DESKTOP_OK
AETHER_READY
```

The memory numbers are usable bytes at boot and free physical frame bytes after the heap and page tables. The timer field reports ticks at verification. Values may differ across builds.

| Check | Observed result |
| --- | --- |
| Host | 23 Rust tests and six Windows setup simulations passed. Formatting and Clippy passed. |
| Cold boots | Both reached the desktop in 1,117 ms and 1,134 ms, including emulator and firmware startup. Each had an independent disk and serial log. |
| Input and persistence | 14 QEMU screen checks across three guests. The first typed Aether, undid and redid an edit, saved by mouse, switched workspaces and saved z with Ctrl + S. It ran help, dragged and resized Notes, tiled, used the right-click menu and saved the Dusk layout. Both restarts restored the layout and both notes. No command replay occurred. |
| Idle | 120 seconds with stable serial output, HLT between interrupts, IF set, a changing uptime display and matching desktop pixels elsewhere. |
| Missing disk | A separate launch without the storage device reported NOTES_OK ram. Typing and Ctrl + S produced Saved in RAM. |
| Windows | Start Aether OS.cmd opened a responsive GTK window titled QEMU (Aether OS). The new COM1 log reached NOTES_OK disk and AETHER_READY. |

Reproduce these checks with [the verification guide](testing.md). The desktop is a kernel-mode preview. The [roadmap](architecture.md) tracks the remaining work.

### Desktop troubleshooting

| Symptom | Action |
| --- | --- |
| Mouse stays inside the guest | Press Ctrl + Alt + G. Click inside again to capture it. |
| Cannot obtain a write lock | Close any previous instance using this notes disk, then reopen the launcher. |
| Changes disappear on exit | Check for Saved to disk in each note. Save layout is a separate command in Settings. |
| Invalid notes volume or RAM only | Close QEMU, preserve a copy of data/notes.img and inspect the latest run log. Never overwrite the only copy during recovery. |
| Splash stays on screen | Read the newest run log under target/aether. Check for AETHER_FAIL and compare with the transcript above. |

---

# Historical M0 and M1 boot record

This section describes the earlier 0.1.0 release only.

## Verified on 25 December 2026

The kernel reached READY in a real QEMU window and in two separate headless boots. Close the window to exit. There is no desktop or input handling in this milestone. The image is for a QEMU virtual machine only.

```powershell
Set-Location -LiteralPath 'C:\workspace\AetherOS'
.\setup.ps1 -Headless
.\dev.ps1 lint
.\dev.ps1 capture
.\dev.ps1 launch
```

### Guest evidence

The final offline Windows PowerShell setup run produced these two independent COM1 files in `target\aether`. Both contained exactly the four lines below.

| Log | Host launch to READY |
| --- | ---: |
| `smoke-1798199483865341400-27328.log` | 793 ms |
| `smoke-1798199485068024000-27328.log` | 766 ms |

```text
BOOT_ENTRY
SERIAL_OK
FRAMEBUFFER_OK 1280x720
AETHER_READY
```

The image builder requests 1024Ã—768. BIOS stage 2 in the pinned release selects a VESA mode with a built-in ceiling of 1280Ã—720. The actual guest reports and renders 1280Ã—720. The capture check verified all 921,600 RGB pixels and observed HLT set with the interrupt flag clear. The PNG came from QEMU's monitor.

The double-click launcher produced a responsive `QEMU (Aether OS)` GTK window, a fresh `run-1798199510923717200-15044.log` with READY and exit status 0 when closed. No change was made to the laptop boot configuration.

### Host and build

| Item | Observed |
| --- | --- |
| Host | Windows AMD64, PowerShell 7.7.0 and Windows PowerShell 5.1 |
| Rustup | 1.29.3, project-local rustup and Cargo homes |
| Rust toolchain | `nightly-2026-12-25-x86_64-pc-windows-gnu` |
| rustc | 1.103.0-nightly, 33686a574 dated 24 December 2026 |
| Cargo | 1.103.0-nightly, 09f5d233d dated 22 December 2026 |
| Targets | `x86_64-pc-windows-gnu` and `x86_64-unknown-none` |
| Link and build tools | LLD 23.1.8, Rust MinGW linker, LLVM dlltool mode, rust-src, LLVM tools, rustfmt and Clippy. MSVC link.exe was absent. |
| BIOS loader and API | rust-osdev 0.11.17, BIOS feature only |
| QEMU | 11.2.0, Windows x64 package dated 18 December 2026 |
| Display backends reported | none, gtk, sdl, egl-headless, curses, spice-app, dbus |
| Guest | pc, TCG, one CPU, 256 MiB RAM, standard VGA, disposable IDE snapshot, no network |

Rust downloads worked in this session. The original Windows GNU build could not find dlltool. The bundled GNU copy then failed to spawn its assembler. Setup now exposes LLVM's existing dlltool mode from the pinned toolchain. Extracting the SHA-256-checked QEMU package under `.tools` avoided a system installation. Both cached setup and a clean installation with no existing Rust proxy on the test PATH succeeded. The clean test reused the verified QEMU installer file and extracted its own QEMU.

Release path trimming removed absolute checkout paths from the BIOS stages. A second source directory containing spaces produced the same kernel and full disk image hashes on this host.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Kernel ELF | 21,136 | `68138fe0f30f6c94a7522d9ae33d1aef68aa576f35c5445144e3cdfa34342ab4` |
| BIOS image | 2,589,696 | `2a18e79f487164c55523041e0d24b8ee5a73de6edaafd93dd3f08b1882e453a5` |

### Repeated boots and idle checks

Twenty separate launches of the release image, spaced two minutes apart, reached READY and passed the CPU and full-screen checks. The median was 784.5 ms, the mean was 812.6 ms and the range was 768 to 1,389 ms. Each PNG had the same SHA-256. The included `evidence/boots/timings.csv` pairs measurements with the guest logs. These are host-observed timings for this machine, with other tests running concurrently.

The release image also completed a 45-minute idle verification. The log stayed unchanged, periodic register checks showed HLT set and IF clear, and both 921,600-pixel captures matched. See `evidence/idle` in the ZIP for the before and after PNGs, the serial log, the verification output and UTC start and end times.

An earlier build before release path trimming also passed 20 launches and a 52-minute idle check. Those runs are separate from the release sample above. The source archive was extracted into a new path containing spaces and rebuilt offline using cached tools and downloaded dependencies. The guest image matched the release SHA-256. The extracted source passed setup, lint, two smoke boots and full-frame capture.

### Failure checks

Host tests passed for framebuffer drawing, serial validation and invalid monitor frames. Six setup simulations checked sequencing, failure handling and shell restoration. Formatting and Clippy passed for host and guest. See [testing.md](testing.md) for the individual checks.

Three additional checks ran in disposable directories during development. Removing the test image produced an early exit. A zero-filled test image timed out after two seconds. A copy of the guest with a deliberate panic after serial initialisation reported `AETHER_FAIL panic` and omitted READY. The runner returned exit code 1 in each case. No fault injection is present in the release source.

### Troubleshooting

| Symptom | Action |
| --- | --- |
| READY stays on the screen | Expected. The vCPU is halted. Close QEMU when finished. |
| Missing Rust, target or LLVM dlltool | Run `.\dev.ps1 doctor` followed by `.\setup.ps1 -Headless`. Keep the local toolchain together. |
| Initial download fails | Check HTTPS access to static.rust-lang.org, index.crates.io, static.crates.io and qemu.weilnetz.de. Retry setup when online. |
| Package hash mismatch | Stop and compare the pinned installer with its publisher or WinGet manifest. Do not bypass the check. |
| Boot times out | Read the new COM1 log and QEMU console error. Confirm BIOS files exist in the emulator's share folder. Retry `.\dev.ps1 smoke -TimeoutSeconds 90` on a slow host. |
| No window backend | Check `.\dev.ps1 doctor` for GTK or SDL. Headless smoke tests can still run. |
| Build cannot replace an open image or executable | Close the previous Aether guest. Retry the build and check the printed exit status. |
