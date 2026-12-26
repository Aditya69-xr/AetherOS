# Aether 0.8.0

## Desktop

The default VirtualBox profile and the QEMU private, persistent, Reader and Full HD profiles now request 4 GiB. The physical frame bitmap covers addresses up to 8 GiB to include RAM mapped above the PCI gap. The kernel heap is 48 MiB. A 4 MiB boot stack accommodates the early bitmap.

The Files window now browses Notes, Home, Temp and System. Use the tabs or left and right arrows, numbered entries and Page Up and Page Down. Home is available on the persistent QEMU launcher and the new VirtualBox Workspace profile. The Workspace disk is separate and unencrypted.

Text rasterization lifts edge coverage slightly. The compositor caches the stack beneath a dragged window to reduce repeated drawing.

## VirtualBox Reader

Run Run-VirtualBox-Reader.cmd. Gxsink uses the existing Windows HTTPS helper over a local serial channel. It displays text pages. The browser engine, native TCP/IP and YouTube playback remain unfinished. The separate Windows YouTube shortcut remains available.

The earlier VirtualBox Reader integration loaded Example Domain over TLS 1.3 with a 4 GiB guest. The latest image was rebuilt after the Files and drawing changes. The 4 GiB QEMU smoke run reported 4,285,386,752 usable bytes. Smoothness varies with host load. The new rendering changes have no measured speedup yet.

VirtualBox can retain memory in saved states and snapshots. Power off private sessions. Existing notes remain in their original location. New VirtualBox workspaces use separate virtual disks.
