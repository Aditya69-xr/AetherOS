# M8 development snapshot

The desktop BIOS image SHA-256 is A26E380ACF32523DD3CB88B88EEA36D4ACCDF601C30CDAEBFE79DCBB367975FA. The lab is a separate boot target. The normal desktop has no network adapter. Gxsink still uses the Windows helper for HTTPS text. Use Run-VirtualBox-Reader.cmd for that profile. Press Ctrl+L, type example.com and press Enter.

VirtualBox names each profile using the image hash. Workspace gets a fresh unencrypted disk on a new build. To open earlier files, start the previous Aether Workspace - 1A126E182B from VirtualBox Manager. No Workspace disk is migrated or bundled.

## Native TCP lab

Run the following from the repository after setup. The first lab build needs the pinned Cargo packages and may fetch missing crates.

```powershell
.\tests\network-lab.ps1
```

The 4 GiB QEMU VM connects its emulated NE2000 only to a Python Ethernet fixture on loopback. No NAT, physical adapter, data disk, system DNS or internet route is provided. The guest polls the receive ring, resolves the peer with ARP and opens one IPv4 TCP socket using smoltcp. A fixed eight-byte request triggers a 32 KiB synthetic reply. This exercises wrapping the adapter ring and streaming through a 2 KiB socket buffer. The peer checks addresses, ports, checksums, sequence numbers and data. Each run compares the ordered frames with the QEMU capture. Removing the final expectation must make the comparison fail.

| Case | Expected result | Frames observed |
| --- | --- | --- |
| Complete stream and close | Accepted | 74 |
| Damaged checksum before valid stream | Bad segment ignored, valid stream accepted | 75 |
| Extra byte | Rejected | 71 |
| Premature close | Rejected | 7 |
| Wrong bytes | Rejected | 7 |

The test clock, sequence seed, addresses and port are deterministic. The lab runs with kernel privileges and accepts a synthetic protocol only. Do not expose it to real networks. Native Gxsink needs a VirtualBox adapter driver, isolated network service, clock and entropy, resolver and verified TLS. A maintained web engine, isolated rendering, sound and video remain open. YouTube-on-Windows.cmd launches a separate host browser.

Cargo.lock pins five new packages for the lab. Their manifest licences are in rust-packages.md. A batch lookup in OSV for those exact versions returned no matches during development. Source review and broad fuzzing remain open.

## Desktop and privacy

Window moves compare overlapping rows before copying. Two small horizontal moves at 1280 by 720 saved at least a quarter of region pixels for Notes and Terminal with exact output. A 16-sample QEMU drag comparison at 4 GiB measured 23.83 ms before and 24.38 ms after the drag change. This includes screen capture and gives no evidence of lower latency. Compare builds with python tests/terminal_latency.py PATH_TO_PREVIOUS_IMAGE --drag.

Gxsink redraws the text and position indicator during scroll and skips document layout on address edits. Tests compare partial updates with full frames at four resolutions. The DNS helper rejects malformed labels and non-integer answer types. Resolver checks count Python connection events only.

A save test once wrote the payload without its commit header. The exact cause was inconclusive. The driver now waits on interrupts after brief polling and uses a two-second guest timer limit per wait while interrupts are enabled. It reports fixed errors over the serial channel. Journal order, flushes and readback remain mandatory. The updated desktop passed keyboard, mouse, save and two restart checks. Forced host stalls are untested.

## Repeat checks

```powershell
.\dev.ps1 lint
.\dev.ps1 test
.\dev.ps1 interact
.\dev.ps1 traffic
.\dev.ps1 privacy
python -I -B -S tests/reader_policy.py
python -I -B -S tests/reader_vm.py
```

These additional tests request example.com through the helper and require the pinned CA bundle. Power off Reader before the VirtualBox check.

```powershell
python -I -B -S tests/reader_connections.py cloudflare
python -I -B -S tests/reader_connections.py google
python -I -B -S tests/virtualbox_reader.py
```
