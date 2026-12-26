# Aether 0.7.0

D:\AetherOS is the active checkout. C:\workspace\AetherOS links there. Keep data/, virtual-machines/ and target/ out of source control. Use [the Windows launchers](../README.md) and see [the release checks](release-07.md). Power off a private VM instead of saving its state.

M5 and M6 meet the bounded boot and file tests described in the report. M7 has interactive windows with cached dragging. Next isolate the long-lived compositor clients, expand the handle-based VFS and move the network driver behind its own process boundary. The network experiment has a separate boot target. Use tests/network-lab.ps1 only in the restricted VM it creates. No downloaded code belongs in the kernel loader. Keep the offline, persistent and Reader configurations separate. See [native browser gates](Gxsink-plan.md).
