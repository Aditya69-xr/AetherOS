# How to verify Aether M1

From PowerShell in the repository root, run `.\setup.ps1 -Headless` first. The command fails if setup, tests, either build stage or a guest boot fails. It never opens a GUI with `-Headless`. Run `.\dev.ps1 lint` and `.\dev.ps1 capture` for the other checks.

## Test boundaries

| Check | What must hold |
| --- | --- |
| `boot-log` | Only one complete, ordered transcript, LF or CRLF, with valid dimensions. Reject wrong case, duplicate or skipped lines, trailing output and panic or failure messages. An incomplete write stays pending. |
| `framebuffer` | RGB and BGR, three and four bytes per pixel, the last pixel, clipped coordinates, unsupported formats, pitch and length overflow, padding, unused fourth bytes, small modes and long versions. Render 360×180, 640×480, 801×601, 1024×768 and 1280×720 into ordinary buffers. |
| `xtask` | A black, truncated or incorrectly sized monitor dump must fail verification. |
| `tests/setup.ps1` | Simulate headless, windowed and four failed setup paths in a space-containing directory. Check command order and caller environment restoration. No real installations or boots in these fixtures. |
| `smoke` | Launch two fresh QEMU processes in sequence. Give each a new, exclusively created COM1 log. Poll at 25 ms intervals and check again 400 ms after READY. Reject early exits or timeout. The runner stops only the child it spawned. |
| `capture` | Read CPU state and a PPM scanout from QEMU over a private standard I/O pipe. Check that the VM is running with the vCPU halted and IF clear. Compare the scanout with the expected RGB frame and save a separate PNG directly from QEMU. |
| `soak` | Repeat serial checks every second, inspect CPU state about once per minute and verify the entire scanout at both ends. Accept 1 to 7,200 seconds. |

The host renders reference pixels in memory using the same drawing library as the guest. A match checks the guest's framebuffer wiring and the actual output of the emulated VGA adapter. A shared layout bug could still match, so review the captured PNG too. No host image is substituted for a guest screenshot.

## Reading the evidence

The normal profile uses `-monitor none`. The capture and soak profiles add only `-qmp stdio` on private pipes. Serial output is always a separate `target\aether\*.log` file. A valid M1 log has four lines and a final newline.

```text
BOOT_ENTRY
SERIAL_OK
FRAMEBUFFER_OK 1280x720
AETHER_READY
```

The dimensions above are from the verified machine. Other valid modes are allowed. The launch-to-READY measurement starts before spawning QEMU and ends when the host first reads the full marker. It includes emulator startup, BIOS, loader, guest and polling latency. It excludes compilation, the 400 ms settling interval and screen capture.

## Recheck a source change

1. Run `.\dev.ps1 test` and `.\dev.ps1 lint`.
2. Run `.\dev.ps1 smoke`. Inspect the two filenames printed in that run.
3. Run `.\dev.ps1 capture`. Open the new PNG and check the version, mode, text and colour order.
4. Run `.\dev.ps1 launch` to check the window. Close the QEMU window to return to the terminal.
5. For a longer check, use `.\dev.ps1 soak -DurationSeconds 2700`.

Never reuse an old READY log to approve a new build. Never replace the generated virtual disk argument with a device path.
