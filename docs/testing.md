# How to verify the desktop

Run these commands from the extracted project root on Windows. Close the interactive guest before building.

```powershell
.\setup.ps1 -Headless
.\dev.ps1 lint
.\dev.ps1 interact
.\dev.ps1 soak -DurationSeconds 120
.\dev.ps1 launch
```

The first command provisions missing tools, runs the host tests and setup simulations, builds the ELF and BIOS image and performs two cold boots. Lint runs formatting and Clippy for host and guest targets. Use `.\dev.ps1 test`, `.\dev.ps1 smoke` or `.\dev.ps1 capture` to rerun individual stages. Use `.\dev.ps1 check` for the serial parser alone.

## Verification boundaries

| Check | What it covers |
| --- | --- |
| Memory | Exclude reserved and partial pages, map holes and page zero. Exercise exhaustion, reuse and double free. Check each new translation and heap allocation, oversize rejection and release in the guest. |
| Desktop | Modifier releases, mouse packet recovery, signed motion, workspace isolation, clipboard, undo, note capacity, failed save, layout validation, small screens, dock clicks and clock-only redraws. |
| Framebuffer | RGB and BGR at 3 and 4 bytes per pixel, pitch and length validation, clipping, padding, reserved bytes and cursor restoration. |
| Notebook | Wrong volume, invalid payloads, newest-slot corruption and interrupted saves at each sector boundary before commit. |
| Setup | Six simulations in paths with spaces including failure propagation and caller environment restoration. |
| Boot | Require one ordered serial transcript with dimensions, memory counts, M4 schedule, fault, cleanup and route markers, breakpoint, PIT ticks, two PS/2 devices, persistent disk and desktop. Reject errors, duplicates and incomplete boots. Each VM has a new log. |
| Capture | Read the CPU over QMP. Verify interruptible idle with IF set. Compare QEMU RGB output against the host-rendered expected scene, excluding the 85Ã—24 live uptime area. Keep a PNG from QEMU. |
| Interact | Send keyboard scan codes and relative mouse events through the emulator. Compare to high-level actions using the same renderer. Type an allowed and a rejected address in Gxsink. Save two different notes, run help, drag, resize, tile, open the launcher, inspect Files and save a new wallpaper with layout. Start two more VMs on the same test disk. Verify Study, a fresh terminal and Focus each time. |
| Soak | Poll serial every second and periodically inspect CPU state. Compare the desktop at both ends. For runs of three seconds or more, require a change in the uptime pixels. |

The pixel tests exercise device handling and presentation. Because both sides use the same renderer, also inspect the PNGs for readability and layout. Scripted clicks follow guest geometry. Test 720, 900 and 1080 profiles. In a manual run, click the guest, type, drag and switch workspaces. Press Ctrl + Alt + G to return control to Windows.

Persistent tests create synthetic disks under `target/aether/`. Only the regular interactive launcher uses `data/notes.img`. Never use a host device path as a guest disk. An unexpected notes disk must be preserved for inspection. A direct guest boot with no notes disk may run in RAM-only mode. The serial suite rejects RAM-only boots. The separate privacy and traffic tests require them. See [0.7 verification and opt-in Reader tests](release-07.md).
