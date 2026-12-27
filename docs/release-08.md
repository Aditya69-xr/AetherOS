# Aether 0.8.0

See [M8 progress](m8-progress.md) for changes after this release and the new image hash.

## Desktop

The default VirtualBox profile and the QEMU private, persistent, Reader and Full HD profiles now request 4 GiB. The physical frame bitmap covers addresses up to 8 GiB to include RAM mapped above the PCI gap. The kernel heap is 48 MiB. A 4 MiB boot stack accommodates the early bitmap.

The Files window now browses Notes, Home, Temp and System. Use the tabs or left and right arrows, numbered entries and Page Up and Page Down. Home is available on the persistent QEMU launcher and the new VirtualBox Workspace profile. The Workspace disk is separate and unencrypted.

Text rasterization lifts edge coverage slightly. The compositor caches the stack beneath a dragged window to reduce repeated drawing.

## VirtualBox Reader

Run Run-VirtualBox-Reader.cmd. Gxsink uses the existing Windows HTTPS helper over a local serial channel. It displays text pages. The browser engine, native TCP/IP and YouTube playback remain unfinished. The separate Windows YouTube shortcut remains available.

## Follow-up verification

The 4 GiB VirtualBox Reader loaded Example Domain over TLS 1.3. A separate disposable VirtualBox Workspace preserved a Study note and a Home file through power-off and restart. Both were reopened from the desktop. The QEMU Reader test followed a local link and checked for unexpected requests on typing, preview and reopen.

The Windows launcher checks disabled network adapters, clipboard transfers, remote display, audio input, USB, recording and serial configuration before launch. Changed settings can stop the launcher. Private sessions can still leave host records. Avoid saving VM state if the contents are sensitive.

The DNS parser rejects duplicate fields, conflicting A and CNAME records and alias loops. Both encrypted resolver choices passed separate connection checks. These observe Python socket events, not all host traffic.

Median drag-to-capture time was 21.19 ms for 0.7 and 21.88 ms for 0.8 in one QEMU comparison of 16 movements per build. This does not establish a speed improvement. Host load and the screenshot operation affect timing.

Image SHA-256 is 1A126E182BE66BF7BD2E17B72B16B301F8D658A34EB6D52E59605806AB9F776C. The follow-up changes affect host tools and tests. The guest image and the existing Workspace disk location stay the same.
