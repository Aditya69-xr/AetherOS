# Aether handoff · 26 December 2026

D:\AetherOS is the active checkout. C:\workspace\AetherOS points there through a junction. Keep data/ out of tests, archives and source control. See the [launcher guide](../README.md), [0.5 report](release-05.md), [architecture](architecture.md) and [approved plan](Gxsink-plan.md).

The M4 acceptance workload now uses ELF loading, private page tables, saved integer context, timer preemption, round-robin scheduling, a three-call ABI, user page fault handling and page reclamation. The Gxsink typed-address service is a real second embedded ELF. Other apps remain privileged. Only build-time executables are supported. Never pass a downloaded executable to this loader.

The first M5 work includes a bounded copy-in and result channel for the router and a temporary directory in the desktop. Continue with a capability table, rights checks and handle revocation, an isolated init task, a read-only initramfs, IPC and moving UI clients out of kernel space. Before additional user tasks, handle general protection and invalid instruction faults without halting the kernel, isolate extended register state and test loader failure cleanup. Keep networking off until the security gates are met. Neither the scratch directory nor the offline page catalog is a general application sandbox.
