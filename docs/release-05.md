# Aether OS 0.5.0 · 26 December 2026

## What runs

This is a Windows-hosted QEMU development build, single-core x86-64 with software emulation. Start with [Run-Private.cmd](../Run-Private.cmd) or [Run-Lite.cmd](../Run-Lite.cmd). The [guide](../README.md) explains the controls. See [the approved plan](Gxsink-plan.md) for the threat model and browser dependencies.

### M4 process isolation

The pinned compiler builds two separate ELF64 executables, worker and router. The loader accepts one page of read-only executable code at a fixed entry address. Only the linked-in binaries are supplied to the loader. Each task receives its own page table root with inherited mappings restricted to supervisor mode, a guard gap and a private writable, non-executable stack. There is no writable code mapping available at ring 3.

The dispatch routine loads a complete integer register frame. Interrupt gates switch to the kernel privilege stack, save the task context and return to a kernel continuation. The scheduler runs tasks in round-robin order at boot. The timer can interrupt a task without its cooperation. The interrupt 0x80 ABI accepts a call number in RAX. Call 0 yields, 1 exits with the value in RDI, 2 returns the task ID. Unknown calls terminate the caller. There are no file, networking or device calls.

| Boot task | Required outcome |
| --- | --- |
| 1 | Retain stack data and R12 through two yields. Exit with 42 after tasks 2 and 3 fault. |
| 2 | Fault on a read of the first task's private stack. |
| 3 | Fault on a supervisor heap read. |
| 4 | Stop a spinning task after three timer slices. |
| 5 | Deny call 255. |
| 6 | Deny instruction fetch on the stack. |
| 7 | Deny writes to executable code. |

The four page faults must match the expected error codes and fault addresses. After restoring the boot root, Aether overwrites the owned stack, code and page tables before returning those frames to the allocator. It verifies the free-frame count after the seven tasks and seven address-routing checks. The serial parser requires the complete M4 marker.

**Limits.** The scheduler runs a bounded acceptance workload and synchronous service requests. Extended CPU state, dynamic linking, general user binaries, asynchronous IPC, broad exception handling, multi-core operation and recovery from every allocation failure remain outside this milestone. The desktop, rendering and note storage are privileged. A kernel bug can still terminate the guest. No security audit or real-hardware certification has been performed.

### Gxsink and early M5 work

Each submitted address is copied into a new user address space. The Rust router accepts up to 96 bytes and returns a numeric identifier. The desktop checks that the identifier and original address exactly match a local page. A missing, incorrect or unrecognised result blocks navigation. Only five compiled text documents exist. Local navigation keeps a bounded session list. The inspector shows static page and capability information. There is no DOM, JavaScript, network broker, extension system or remotely accessible debug service.

The /tmp directory is a bounded in-memory collection shared between terminal panes. It cannot access host paths. The persistent notebook format is unchanged. M5 still needs a VFS, handles and user-mode init. A maintained engine needs a much larger OS interface including IPC, threads, files, sockets, TLS, a trust store, font services, update verification and process sandboxing. Exposing the privileged desktop to untrusted web content would break the approved security model.

### Privacy checks and limitations

RAM-only launch omits the notes disk, guest NIC and serial file. The last command output remains visible per pane, while command recall is off. Alt + P closes Gxsink, dropping its navigation state. Ctrl + Shift + K clears terminals and the guest clipboard in the privacy panel. In a RAM-only session, Ctrl + Shift + X followed by Enter also resets the workspaces, temporary files and notes, including undo state. This action removes access through the UI. It cannot guarantee erasure from every allocation or from host storage. The persistent launcher saves unencrypted notes and layout. No saved password or bookmark store exists.

The Windows QEMU binary rejected dump-guest-core=off during a test launch. The Windows profile has no such protection. The host can observe guest memory and may retain swap, snapshots, screenshots or crash dumps. On other hosts the launcher requests the restriction and does not retry without it. Those hosts have not been tested.

The isolated traffic test first required a real firmware packet on a single-peer hub with no host network backend. It then recorded Aether startup, RAM note editing, typed navigation to aether://terminal, rejection of https://example.invalid, creation of /tmp/test, an Up key with recall disabled, session reset and five seconds of idle time. The control recorded 479 bytes. Aether produced the empty 24-byte Ethernet pcap header. The ordinary private guest separately passed the no-NIC and no-notes-disk inventory test and discarded a synthetic note on restart. These checks cover only the tested guest scenarios. The virtual link test cannot detect Windows host traffic or establish anonymity.

## Display and validation

The QEMU 32-bit BGRX path copies whole pixels. Other formats retain the reserved-byte-preserving fallback. Prompt completion and ordinary local commands can repaint the terminal body. Address bar typing repaints the bar, and the compositor skips unrelated dock and header work. Pixel tests compare partial and full rendering, including clipped edges and padded pitch.

The release image SHA-256 is `B24828B62EC1C3BF1FB6A8232AE60CA98C6054ACED99998DE576A40EF7798885`. The image ran in QEMU with these boot measurements. Free frames exclude the reserved kernel heap and do not measure Windows memory use.

| Display | Guest allocation | Usable bytes | Free bytes after setup |
| --- | ---: | ---: | ---: |
| 1280×720 | 256 MiB | 262094848 | 236871680 |
| 1600×900 | 1 GiB | 1067401216 | 1042161664 |
| 1920×1080 | 2 GiB | 2141143040 | 2115899392 |

Formatting, Clippy, 42 Rust tests and six setup simulations passed. The host tests include ELF header mutations and truncations, scratch directory bounds, private reset and rejection of persistent reset, malformed local addresses and pixel comparisons. These deterministic tests leave room for coverage-guided fuzzing and independent review.

Reproduce after provisioning with the [testing guide](testing.md). Run each task separately with no interactive VM holding the image open.

```powershell
.\dev.ps1 lint
.\dev.ps1 test
.\dev.ps1 smoke
.\dev.ps1 interact
.\dev.ps1 interact -Display 720 -Ram 256
.\dev.ps1 interact -Display 1080 -Ram 2048
.\dev.ps1 privacy
.\dev.ps1 traffic
.\dev.ps1 soak -DurationSeconds 60
.\dev.ps1 latency
```

The fixed release image passed two cold boots, 60 seconds of idle time and three interaction runs with 21 checked frames and two restarts per profile. Expected and observed pixels share the same rendering code, so comparisons catch input and presentation errors but cannot establish visual quality on their own.

### Timing on the Windows host

The test alternated the 0.4 and 0.5 images with one emulated CPU at 1600×900 and 1 GiB RAM. Each run opened Study Notes, warmed up once and measured 20 keypresses, including QMP submission, a full PPM capture and host file reads until pixels changed. The previous image came from the verified 0.4 archive. Host power state and CPU scheduling were uncontrolled.

| Pair | 0.4 median (ms) | 0.5 median (ms) | 0.4 p95 (ms) | 0.5 p95 (ms) |
| --- | ---: | ---: | ---: | ---: |
| 1 | 54.78 | 57.06 | 65.49 | 76.98 |
| 2 | 55.21 | 53.75 | 69.03 | 64.32 |
| 3 | 58.65 | 56.17 | 67.93 | 76.71 |
| 4 | 65.2 | 57.37 | 82.62 | 69.31 |
| 5 | 55.93 | 56.62 | 68.43 | 65.64 |

The middle of the five run medians was 55.93 ms for 0.4 and 56.62 ms for 0.5. A separate 1280×720 Lite run with 1 GiB measured 43.99 ms median and 50.75 ms p95. These tests do not measure sustained FPS, dragging, terminal Enter latency or the time to physical display. Expect variation with host load.
### Terminal command timing

Run `python tests/terminal_latency.py PATH_TO_0.4_IMAGE` on Windows with Python 3.11 or later. It verifies the older image hash, uses two RAM-only VMs in sequence, alternates ls and clear in the Build terminal, discards the warm-up pair and measures 12 Enter events per build. The measured median from Enter to the first changed terminal pixels in a PPM was **141.51 ms on 0.4 and 120.31 ms on 0.5**. This is about 15% lower in this one comparison. Private history and output handling also changed. Notes typing showed no clear gain. Software emulation and host capture overhead still cause noticeable delays.
