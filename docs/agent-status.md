# Aether desktop handoff · 26 December 2026

The active checkout is D:\AetherOS. C:\workspace\AetherOS is a junction to it. Use [the launch guide](../README.md), [release evidence](release-04.md) and [approved plan](Gxsink-plan.md). Keep data/ out of archives, fixtures and source control. The old HTML, [concept art](Aether-Build-concept.png) and 0.3 evidence are historical.

M2 and M3 are running. Version 0.4 adds the developer desktop, RAM-only launcher and first M4 protection check. Only the fixed instruction sequence in the boot check runs at ring 3. The desktop still runs in ring 0. Do not feed the probe external instructions.

Continue M4 with saved and sanitized CPU contexts, process lifetime management, bounded scheduling, validated syscall arguments, fault teardown and an executable loader. Exercise independently failing processes before moving UI clients out of the kernel. Keep networking disabled. The test-only traffic command uses an isolated hub. Gxsink still needs the OS capabilities and release gates in the plan. Preserve the current disk format until migration tests on copies pass.
