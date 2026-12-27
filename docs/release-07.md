# Aether 0.7.0 • 26 December 2026

[Controls and installation](../README.md) · [Browser plan](Gxsink-plan.md)

## Desktop and VirtualBox

Run-VirtualBox.cmd creates a 1 GiB, single-CPU BIOS VM with a private copy of the boot image. The local Oracle VirtualBox 7.2.20 build booted at 1280×720 with VBoxVGA, a custom video mode, IDE and PS/2 input. The test profile used hardware virtualization. QEMU remains useful for the 900p and 1080p profiles, the separate persistent data disk, screenshot comparisons and the opt-in Reader. The two emulators use different integration mechanisms. VirtualBox does not receive the QEMU Reader serial channel.

Graphite is the default theme. Click the 24-hour clock for the local date. The guest reads the virtual RTC, advances with timer ticks and checks the RTC again every 30 seconds. A paused VM may briefly show stale time. Alt + C opens Calculator. Calculations use checked, scaled integers, evaluate left to right and truncate at six decimal places.

## M5 and M6 acceptance scope

The build packs an allowlist of three system files into an immutable RAM image with generated offsets. The terminal resolves exact paths and lists the generated directory. The unprivileged diagnostic uses handle-based length and byte reads. Boot checks that an offset at EOF and a revoked handle fail, that init cannot launch the service twice and that the diagnostic returns a result by IPC. The table still has four slots, messages carry one word and the apps are embedded at build time. A general-purpose process manager and file system accessible by arbitrary unprivileged programs remain outstanding.

The QEMU IDE data volume now journals a fifth record for /home after the original three notes and layout. The disk driver permits only the reserved sector range on the expected virtual volume. A candidate directory becomes visible after write, flush and readback. On a reported save error /home goes offline for the session. A failed flush may leave either valid generation on disk. The mount rejects malformed records. Tests cut multi-sector writes at 17 points and remounted the previous generation. A QEMU test wrote a file through Terminal and verified the displayed content after two restarts on a disposable disk. Personal data was excluded. There is no disk encryption or secure deletion.

## M7 and responsiveness

Cached drags copy the opaque interior of the active Notes or Terminal surface within the compositor buffer, then reconstruct the exposed strips. Resizing, invalidated content and overlays use the regular repaint path. A regression test compares pixels against a full repaint after horizontal, vertical, overlapping and edge-clamped movements. Text drawing clips glyph loops before reading pixels. Shadows use three passes.

On this Windows host, two QEMU comparisons at 1600×900 across 16 horizontal movements each showed the following median time to the first changed captured row. The second comparison reversed the build order.

| Test | 0.6 | 0.7 |
|---|---:|---:|
| Drag, older first | 124.84 ms | 66.67 ms |
| Drag, newer first | 130.00 ms | 73.19 ms |
| Terminal Enter, first run | 20.93 ms | 19.70 ms |
| Terminal Enter, second run | 18.57 ms | 20.30 ms |

The terminal benchmarks preceded the final drag optimization. They show no consistent gain. Host load varied considerably. An earlier comparison before caching measured approximately 40 ms for both drag builds. Results include QEMU control and PPM capture. They do not establish monitor FPS, VirtualBox latency or lag-free performance. Reproduce with `python -I -B -S tests/terminal_latency.py path-to-0.6.img --drag`. Omit --drag for terminal commands.

## Browser, privacy and networking

Reader adds four temporary tabs, a one-step web forward action, address aliases and clickable destination previews. Sites still see the host address. The resolver sees the domain. Each Windows fetch worker gates Python socket events to one encrypted DNS connection followed by one resolved IPv4 endpoint on 443. Unsupported response framing and ambiguous encodings are rejected. Unit tests cover duplicate permits, unexpected connections and incorrect framing. CPython audit hooks are defense in depth. They cannot confine a compromised native library or hide activity from the host. The Windows processes remain trusted. See [the Reader threat boundary](release-06.md).

Live guest tests loaded Example Domain and Python.org. The Rust book also returned readable text to the helper. YouTube's response exceeded the 512 KiB limit. The shortcut cannot play videos. The separate YouTube-on-Windows.cmd opens a fixed address in Edge InPrivate only when launched by the Windows user. Edge has separate network and privacy behavior. No guest command invokes it.

The following describes the original 0.7 test. See the [updated TCP test](m8-progress.md) for the current command.

A separate bare-metal Rust test target implements a bounded NE2000 transmit and receive path. Run `./tests/network-lab.ps1` after setup. It creates a separate image under target/link-lab and uses [QEMU restricted user networking](https://www.qemu.org/docs/master/system/invocation.html) with IPv6 off and no forwarding. The guest exchanges one ARP request and reply with the virtual gateway. The capture test checks both frame bodies and rejects additional traffic. This is local Ethernet only. Neither that adapter nor the test image is part of the normal desktop. Native internet still needs an isolated network service, IP and TCP, a trusted time source, secure entropy, audited TLS and certificate maintenance. A maintained rendering engine and enforceable site isolation are required before enabling active content.

## Verification

Release BIOS SHA-256 is `A4127AF66511E00CCBA81AAC9997F3E23D64D14880916623859DAE2D67EBA77F`. The ZIP excludes personal notes, registered VM disks, toolchains, and host browser dependencies.

Rust lint, 51 Rust tests, six setup simulations and eight offline Reader tests passed. Both encrypted DNS providers passed live connection checks. The offline guest capture contained zero packets. Reader tests saw no extra request on typing, previewing, switching tabs or reopening. The 720p and 1080p restart runs, 60-second idle run and live Reader tests preceded the final drag cache. The final 900p desktop run covers drag, resize, tiling, calculator and disk recovery. VirtualBox and QEMU were tested on this PC only. Real hardware boot, full parser fuzz coverage, independent security review, system-wide Windows traffic capture and resistance to forensic recovery remain unverified.
