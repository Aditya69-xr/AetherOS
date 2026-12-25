# Aether architecture

## M1 implementation

```text
Windows host                       QEMU PC guest
------------                       -------------
dev.ps1
  |-- cargo (bare metal)
  |     kernel ELF ----.
  |-- cargo (host)     |
  |     xtask <--------'
  |       |
  |       +--> aether.img -------> SeaBIOS + virtual IDE snapshot
  |                                  |
  |                               Rust BIOS stages
  |                                  |
  |                               BootInfo + ELF entry
  |                                  |
  |                               mask IRQs, initialise COM1
  |                                  |
  |                               validate framebuffer
  |                                  |
  |                               draw Aether --> virtual VGA
  |                                  |
  |-- boot-log <---- serial file -- READY, then CLI + HLT
  |
  '-- capture only <---- QMP pipe -- monitor reads VGA and CPU
```

`kernel/src/arch/x86_64` owns all handwritten assembly, including bounded COM1 polling and the idle policy. `kernel/src/main.rs` takes the exclusive bootloader-provided framebuffer borrow, maps the colour format and reports failures. `crates/framebuffer` is safe, allocation-free Rust. It checks the pitch and total extent before any pixel write. The same crate runs on byte arrays during host tests.

`xtask` is a native Windows executable. It builds a BIOS image with the matching rust-osdev bootloader, starts QEMU using separate arguments and validates fresh evidence. The image path is fixed relative to the repository. No shared folder, host block device, network or hardware passthrough is configured.

Everything below is a roadmap. The M1 guest has no task scheduler, heap or userspace.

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
