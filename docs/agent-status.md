# Aether desktop handoff

The 25 December 2026 continuation extends the earlier M1 handoff through M2 and M3, with a working desktop requested ahead of the full user-space architecture. Local project root on the original machine is `C:\workspace\AetherOS`. Git commit `4c7ca57` preserves the first-boot build. The original Antigravity documents and launcher remain for reference.

## Current state

Use [the controls and setup guide](../README.md). The guest has a guarded heap, exception and IRQ handling, timer, keyboard, mouse, software rendering, three workspaces and a separate virtual disk for notes and layout. These are selected M6–M8 features. The apps share kernel privilege and use a built-in event loop. There is no general filesystem or process isolation.

## Next engineering work

M4 still needs a scheduler, isolated address spaces, an ELF loader, ring 3 transitions and a minimal syscall interface. First exercise context switches and exception containment with test tasks in a disposable VM. Keep the current desktop working as a reference while introducing user-mode clients. Before changing the disk format, test a migration on a copy. Keep `data/` out of test fixtures and archives. See [boot evidence](boot.md) and [regression tests](testing.md).
