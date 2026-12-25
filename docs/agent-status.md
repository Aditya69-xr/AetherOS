# Aether desktop handoff

The 25 December 2026 continuation extends the earlier M1 handoff through M2 and M3, with a working desktop requested ahead of the full user-space architecture. The active project is `D:\AetherOS`. The old path `C:\workspace\AetherOS` is a Windows junction to that location. Git commit `4c7ca57` preserves the first-boot build. The original Antigravity documents and launcher remain for reference.

## Current state

Use [the controls and setup guide](../README.md). The guest has a guarded heap, exception and IRQ handling, timer, keyboard, mouse, software rendering, three workspaces and a separate virtual disk for notes and layout. These are selected M6–M8 features. The apps share kernel privilege and use a built-in event loop. There is no general filesystem or process isolation.

## Design review

See [the Gxsink and Aether plan](Gxsink-plan.md) for the 1–2 GiB memory goal, crisp display modes, developer terminal, browser feasibility, threat model and security tests. The user requested a plan and approval before code. At this handoff, no post-0.3.0 implementation is approved. Once approved, focus on frame accounting and display latency first, then terminal usability and the kernel isolation work. The [concept](Aether-Build-concept.png) and [generation brief](Aether-Build-prompt.md) illustrate future work.

## Next kernel work

M4 still needs a scheduler, isolated address spaces, an ELF loader, ring 3 transitions and a minimal syscall interface. First exercise context switches and exception containment with test tasks in a disposable VM. Keep the current desktop working as a reference while introducing user-mode clients. Before changing the disk format, test a migration on a copy. Keep `data/` out of test fixtures and archives. See [boot evidence](boot.md) and [regression tests](testing.md).
