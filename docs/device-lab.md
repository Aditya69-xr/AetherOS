# Aether device lab

This profile runs the Aether desktop in a disposable offline QEMU PC with 4 GiB RAM. Only the generated virtual EFI disk is attached. There is no network, Windows browsing service, shared directory or physical storage mapping. The default VirtualBox internet image remains separate.

## Run from the checkout

Use the pinned Rust tools and local QEMU installation. The tests require the QEMU x86-64 EDK2 code image and Python 3.

~~~powershell
.\scripts\build-storage.ps1
python -I -B -S tests/storage.py
.\scripts\build-storage.ps1 -Audio
python -I -B -S tests/storage.py --audio
python -I -B -S tests/storage.py --audio --bad-mirror
python -I -B -S tests/storage.py --audio --bad-fat
python -I -B -S tests/storage.py --audio --large
python -I -B -S tests/storage.py --audio --large --bad-mirror
python -I -B -S tests/storage.py --audio --large --bad-fat
python -I -B -S tests/storage.py --audio --large --moved
python -I -B -S tests/storage.py --audio --large --moved --ambiguous
~~~

The large variant builds a sparse 512 GiB QCOW2 disk with a 1 MiB aligned EFI partition. The test rereads the complete front and backup regions before boot. It checks the reported sector count and both high and low addresses. No 512 GiB host file is allocated. The small disk still uses the original 4,224 sectors. Neither path accepts a host disk argument.

The moved tests place the controller at slot 11. The ambiguous variant adds an empty AHCI controller at slot 12. The kernel must refuse to set up either device before mapping storage registers. The write-enabled journal test still requires a single supported controller at slot 5 and its own disk marker. This is not PCI bridge traversal or general hardware support.

The first negative run changes only the backup disk identity and recomputes its CRC. The second changes an unused entry in the backup FAT. Both drivers must reject each mismatch before the desktop or audio starts. The two builds share target/storage. Match the flags to the most recent build. Each test boots twice with a fresh disk copy and a snapshot layer. The first guest uses an emulated ICH9 AHCI controller. The second uses a QEMU NVMe controller. In a normal run each VM must reach the desktop and report the expected controller and successful GPT verification. Both original and copied backing files must remain byte-identical. The test leaves logs and temporary files in the directory printed at startup.

## What these checks cover

* The kernel reserves DMA memory before initializing the frame allocator. It scans function zero of all 32 PCI slots on bus zero for an approved controller, maps device registers with supervisor access and uses bounded polling. The AHCI path issues one-sector READ DMA EXT commands to port zero. The NVMe path identifies namespace one, checks its LBA format, sets up one I/O queue pair and exercises completion phase changes.
* The kernel reads primary and backup GPT headers, both partition entry arrays and the EFI boot sector. The offline kernel gets capacity via ATA IDENTIFY DEVICE or NVMe Identify Namespace and locates the backup at the final logical block. This lab expects 512-byte sectors with a sector count that fits in 32 bits and a fixed 4,096-sector EFI volume. The journal lab keeps its fixed disk size. The VirtualBox internet profile also queries AHCI capacity and binds the backup GPT to the final sector. It expects an 8,192-sector EFI partition starting at sector 2,048. Its export tool accepts 64 MiB by default or a 96 MiB test disk. A read-only FAT12 reader then compares both allocation tables, follows up to eight short-name components, and streams both EFI/BOOT/BOOTX64.EFI and the root kernel through the driver. A shared bitmap catches cycles and overlap across both paths. The loader must have the expected x64 PE header and EFI application subsystem in its first sector. It limits reads to the validated partition, rejects cycles and checks the chain length against the directory entry. Tests compare the guest byte count and CRC32 with the original build. The guest never executes the data it rereads. No untrusted disk offset becomes a DMA pointer. CRCs protect against accidental corruption. Authenticity requires a separate verified boot design.
* The optional AC97 test streams eight seconds of diagnostic PCM on PCI slot 6. Four reusable 20 ms blocks feed a 32-descriptor ring. Each block has a distinct amplitude. Two extra silent blocks let the sink drain. QEMU routes it to a local file. The test checks 48 kHz, signed 16-bit stereo, every sample of all 384,000 active frames and channel polarity. Missing, repeated and reordered blocks fail the test. No microphone, host speaker, external media or network source is used. QEMU can report unavailable capture inputs and leave both WAV length fields unset. The test checks the format and reads the actual PCM payload.

The normal image has no runtime block service, long filenames, directory editing, storage writes, flush support, hotplug handling, IOMMU configuration or physical-device compatibility claim. These profiles assume the supplied emulators. Never attach a host disk to this test. Audio runs in a blocking driver test during boot. Gxsink plays a local silent VP8 file in the separate internet profile. Streaming, synchronized audio and a maintained web runtime are still pending.

## Interrupted writes

~~~powershell
.\scripts\build-storage.ps1 -Journal
python -I -B -S tests/journal.py
~~~

This separate offline kernel is incompatible with internet, network-lab and audio-lab builds. The test makes fresh disk files under target/journal and accepts no device path. A private flash file holds UEFI variables so firmware settings stay off the boot partition. The kernel validates the fixed GPT layout and both mirrors, boot files, second partition identifiers, sector range and test marker. Only the two synthetic test strings are saved. The data is unencrypted. Do not boot this lab on physical hardware.

For each controller the guest commits alpha, flushes the next payload and halts before writing the commit record. The test stops QEMU at that point. The next boot must recover alpha before saving beta. Another cold boot checks beta. After deliberate corruption of beta the guest must recover alpha again. Invalid volume markers and incorrect partition identifiers must cause failure before writes. The harness checks all disk bytes against an independently constructed expected image after every run. This models an interruption at a specific flush boundary. Hardware power loss, torn sectors, real drive caches and encrypted user data remain untested.

Controller references include the [Intel AHCI specification](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/serial-ata-ahci-spec-rev1-3-1.pdf) and [NVM Express base specification](https://nvmexpress.org/wp-content/uploads/NVMe-NVM-Express-2.0a-2021.07.26-Ratified.pdf).

## Variable size VirtualBox check

Build the native internet image first. These commands create a new export and test a disposable copy with the serial diagnostic port enabled only for the first boot.

~~~powershell
./scripts/virtualbox.ps1 -Internet -Uefi -PrepareOnly -Portable -VirtualSSD -SsdMiB 96 > target/portable.log
./tests/portable.ps1 -VirtualSSD
~~~

The test compares the guest sector count with the unpacked image size before checking both file digests. No physical disk paths are accepted. Hardware still needs PCI discovery, compatible DMA and interrupt support, input and network drivers, verified boot and a dedicated test disk.
