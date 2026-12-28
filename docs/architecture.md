# Aether architecture

See [0.7.0](release-07.md) for current graphics, isolation and private launch details.

## Historical desktop preview, version 0.3.0

Windows runs the project-local Rust build and QEMU. The guest uses a BIOS loader and runs the Aether kernel on a single virtual x86-64 CPU. The host passes a snapshot of the raw boot image, a separate notes disk and a serial file. The desktop, pointer, window state, editing and disk I/O all run in the guest. QMP is present only in verification runs, on private pipes.

```text
Windows                                      QEMU guest
dev.ps1 --> cargo --> ELF --> xtask
                                 |           BIOS loader
                          aether.img ----------> kernel
                                                 |   |
     COM1 log <--------------------------- diagnostics |
                                                    event loop <--- PIT + PS/2
                                                     |      |
     data/notes.img <---- virtual IDE <----- notebook       |
                                                    desktop + apps
                                                            |
     QEMU window <----------------------------- VGA framebuffer
```

### Memory and interrupts

The loader maps physical memory at a dynamic offset. The early allocator admits complete usable 4 KiB frames, excludes page zero and vetoes any frame touched by a reserved range. Its two bitmaps cover the first GiB. Memory above that stays unavailable. The active page table receives a 24 MiB supervisor-only, non-executable heap with an unmapped page on each side. Boot verifies translations, fallible heap growth and reclamation. There is no swapping or dynamic heap expansion.

The x86 module installs a GDT, TSS, separate double-fault stack and IDT. A software breakpoint must return once. A remapped PIC delivers approximately 100 PIT ticks per second and the two PS/2 IRQs. The handlers queue bytes and acknowledge hardware. The foreground loop decodes input, edits application state and presents pixels. It disables interrupts before checking for queued input and uses STI plus HLT when idle. Fatal exceptions report through bounded COM1 output.

### Desktop and disk

The host build rasterises Lato at six sizes. The guest draws the wallpaper, applications and text into a software buffer and restores the cursor from that buffer. Pointer-only movement updates the old and new cursor bounds. Uptime normally updates a small rectangle. App or layout changes redraw the scene. The Memory panel displays counts from the frame allocator and heap. In this version the frame pool stops allocating after setup.

The primary IDE slave must match the intended serial, capacity and volume header. The driver restricts writes to sectors 1â€“136. Each of three note records and one layout record has two 17-sector slots. A save writes the other slot's payload, flushes, writes a versioned header with checksums, flushes again and reads the result back. Mount selects the newest valid generation for each record. A malformed layout is ignored. Terminal commands, clipboard and edit history are never part of a session record. Notes are plain text and a prior generation may remain on disk.

## Roadmap

M2 and M3 are implemented for the QEMU profile. To make the requested desktop usable early, the build also includes selected M6â€“M8 features as kernel components. The following table describes the intended separation after M4 and M5. The M4 acceptance tasks and Gxsink address and document validators now use isolated user address spaces. The offline desktop apps still run in the kernel. The native internet build moves these apps into a shared [user desktop](native-internet.md#desktop-supervision).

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
| M11 preview | [Guest-native HTTPS](native-internet.md) and an isolated response parser | Live HTTPS with no serial bridge, certificate rejection, a traffic allowlist test and a portable VM. Process separation of UI, transport and rendering is still open. |

### Kernel engineering rules

- Track physical and virtual addresses with distinct types. Reserve firmware, kernel, stack, page tables and framebuffer memory. Use guard pages and non-executable mappings where supported. Do not assume physical memory is directly accessible.
- Begin with a simple round-robin scheduler. Keep interrupt handlers bounded, defer expensive work to queues and document lock order. Track stack sizes and save all required CPU state. Add multiple CPUs only after single-core behaviour is reliable.
- Expose a small, explicitly versioned syscall contract. Validate user pointers, lengths and arithmetic. Keep per-process handle tables with rights, generation numbers and revocation. No reliance on an unstable Rust ABI across process boundaries. A documented machine calling convention does not require writing C.
- Confine unsafe code to narrow, reviewed modules. Explain safety invariants beside each block. Deny unsafe operations in unsafe functions unless scoped explicitly. Never trust a device length, filesystem entry or client surface size.
- Test recovery on disposable images only. Keep the boot image replaceable and the data image separate. Start with a deliberately limited file format, version records and a documented recovery path. System updates must not overwrite the only working image.
- Run deterministic host tests first, then emulator integration tests. Publish measured boot times, memory usage, frame times and supported devices. Never invent a comparison against Windows or Linux.
