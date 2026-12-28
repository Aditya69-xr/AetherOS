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
~~~

The negative run changes only the copy of the backup disk identity and recomputes its CRC. Both drivers must reject it before the desktop or audio starts. The two builds share target/storage. Match the flags to the most recent build. Each test boots twice with a fresh disk copy and a snapshot layer. The first guest uses an emulated ICH9 AHCI controller. The second uses a QEMU NVMe controller. In a normal run each VM must reach the desktop and report the expected controller and successful GPT verification. Both original and copied backing files must remain byte-identical. The test leaves logs and temporary files in the directory printed at startup.

## What these checks cover

* The kernel reserves DMA memory before initializing the frame allocator. It recognizes fixed PCI identifiers and slots, maps device registers with supervisor access and uses bounded polling. The AHCI path issues one-sector READ DMA EXT commands to port zero. The NVMe path identifies namespace one, checks its LBA format, sets up one I/O queue pair and exercises completion phase changes.
* The kernel reads primary and backup GPT headers, both partition entry arrays and the EFI boot sector. All 67 sector addresses come from the expected image geometry. No untrusted disk offset becomes a DMA pointer. CRCs protect against accidental corruption. Authenticity requires a separate verified boot design.
* The optional AC97 test sends one short stereo PCM diagnostic buffer through the emulated output device on PCI slot 6. QEMU routes it to a local file. The test checks 48 kHz, signed 16-bit stereo, the expected frame count and channel polarity. No microphone, host speaker, external media or network source is used. QEMU can report unavailable capture inputs and leave both WAV length fields unset. The test checks the format and reads the actual PCM payload.

The storage implementation has no general read API, file access, writes, flush support, hotplug handling, IOMMU configuration or physical-device compatibility claim. These profiles assume the supplied emulators. Never attach a host disk to this test. Audio is a single-buffer driver test. Gxsink still needs media decoding, streaming, synchronized presentation and a maintained web runtime.

Controller references include the [Intel AHCI specification](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/serial-ata-ahci-spec-rev1-3-1.pdf) and [NVM Express base specification](https://nvmexpress.org/wp-content/uploads/NVMe-NVM-Express-2.0a-2021.07.26-Ratified.pdf).
