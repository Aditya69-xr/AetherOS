# M8 workspace checks and M9 backend preview

This build keeps the desktop, Reader and network experiment separate. The desktop BIOS image SHA-256 is 6398B813583C07065D4D5C1FD168B2451B51F9DF697989DC4B1715D3639F3F78. The separate PCnet test image SHA-256 is 247FC08C5DCBE963413130F8BDE7F91ADEAD25320EEC5109C7CA06F7431CAC83.

## Workspace

VirtualBox creates a separate Workspace for each build. The 6398B81358 profile starts empty. Open the earlier Aether Workspace - A26E380ACF in VirtualBox Manager to see files from that preview. There is no automatic migration. Workspace disks remain unencrypted.

The QEMU interaction check now saves different notes in Study, Build and Focus. It exercises the launcher, layout and settings, then compares the restored desktop and each note after two cold starts. It uses synthetic media. The application code still runs in the kernel. Full independent app suspension and user-mode desktop isolation remain open.

## Native TCP on VirtualBox

Run the following from the repository after setup with VirtualBox 7 and Python 3.11 or later.

```powershell
.\tests\virtualbox-network.ps1
```

The test builds pcnetcheck separately, assigns a fresh internal switch to two temporary VMs and verifies that the other seven adapters are off. Each guest runs Aether on an emulated Am79C973. The client uses 4096 MiB and the fixture server uses another 256 MiB. The driver uses PCI I/O, a bounded DMA area, eight receive slots and one transmit slot. See the [AMD device reference](https://www.amd.com/content/dam/amd/en/documents/archived-tech-docs/datasheets/21510.pdf) for the descriptor layout.

The guests exchange ARP and establish a single TCP connection. The server returns a deterministic 32 KiB stream. Separate packet traces must agree per direction. The verifier checks Ethernet and IP endpoints, checksums, ports, data and connection close. It rejects added handshakes, unknown frames and missing or duplicated final acknowledgements. Two runs passed with 62 and 58 frames respectively. Per-run captures and status logs stay under target/pcnet-lab. No web page or private data is used.

This lab uses test addresses, a synthetic clock and predictable sequence seed. It has no gateway or default route. The driver is polling-only, assumes a fixed PCI slot and reserves DMA memory in a boot image without a general allocator. Do not load it into the desktop or attach it to a public network. Desktop integration requires reserved DMA frames, isolated network service, real timing and entropy, DNS and verified TLS. A maintained browser engine, site isolation and audio/video are still missing.

## Gxsink Reader

The Windows helper handles HTTPS. GX3 grants eight bytes of serial credit at a time in VirtualBox. GX4 retains one byte in QEMU because the longer synthetic document stalled with batching there. Both check the reply length and request ID. Old GX1 guests can use the updated helper.

The VirtualBox fixture returned 4643 bytes with 582 acknowledgements including framing. The final live check loaded Example Domain over the helper. The QEMU fixture verified two explicit requests, including navigation, with no request during typing, link preview or reopen. Timing varies under host load. These measurements do not establish a desktop frame-rate improvement.

## Offline package experiment

PowerShell 7.2 or later is required only for this experiment. The verifier consumes a byte array with an eight-byte AETHBI01 marker, a little-endian unsigned 64-bit generation, a 512-byte-aligned BIOS image of 512 bytes to 16 MiB and a 384-byte RSA-PSS SHA-256 signature over the preceding bytes. The caller supplies the trusted public key and installed generation independently. Only a strictly newer signed image is returned. No installation happens.

Tests use transient keys for a real image round trip, wrong key, truncation, extension, rollback, replay and 136 byte mutations. There is no production key, protected version store, atomic installer or recovery boot yet. The downloadable development ZIP is unsigned.

## Repeat checks

```powershell
.\dev.ps1 lint
.\dev.ps1 test
.\dev.ps1 interact
.\dev.ps1 traffic
.\dev.ps1 privacy
pwsh -NoProfile -File tests/image-package.ps1
python -I -B -S tests/reader_policy.py
python -I -B -S tests/reader_vm.py
python -I -B -S tests/virtualbox_reader.py --fixture
```

With Reader powered off, run the following live check to request example.com.

```powershell
python -I -B -S tests/virtualbox_reader.py
```
