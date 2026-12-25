# Codex handoff

Codex picked up the Antigravity starter on 25 December 2026 in `C:\workspace\AetherOS`. The local handoff and v3 brief define the scope through M1. The original files remain available in the baseline Git commit `b437b78`. See [boot.md](boot.md) for fresh guest results.

**Current state**  
The project builds a real x86-64 Rust kernel and starts it under QEMU on Windows. The project-local toolchain and QEMU are ready. Run `.\dev.ps1 launch` for the last image or `.\dev.ps1 run` to rebuild. Do not start another IDE agent against the same files. The legacy `Start-Antigravity.cmd` and original brief remain for reference.

**Next session**  
Begin M2 only when requested. First isolate the translation of bootloader memory regions into usable, page-aligned physical frame ranges. Test gaps, overlaps, overflow and reserved ranges in host tests before giving any allocator to the kernel. Preserve the M1 smoke and capture checks. Desktop windows, input, processes and persistence are later milestones.
