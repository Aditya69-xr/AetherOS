# M9 backend and M10 firmware preview

This development build identifies as 0.8.0. Previous releases keep separate VirtualBox machines. The new Workspace starts empty and stores unencrypted data. Keep sensitive files off these images.

## Choose a guest

* **Run-VirtualBox-Reader.cmd** opens the Windows-assisted HTTPS Reader. Press Ctrl + L, type **example.com** and press Enter. Try **yt jNQXAC9IVRw** for a public video preview. Clean watch links, embed URLs, Shorts and youtu.be links with an 11-character ID also work as preview inputs. The helper requests YouTube oEmbed metadata and displays only title and channel. It ignores HTML, players and thumbnails. Aether has no video, audio or JavaScript runtime. The full homepage can exceed the text limit.
* **Run-VirtualBox-Native-Lab.cmd** uses guest PCnet and TCP to load fixed text from another Aether VM. Press Ctrl + L, enter **lab** and press Enter. The internal switch has no public route. Public networking still needs guest entropy, trustworthy time, an isolated network service, DNS, TLS and policy tests.
* **Run-VirtualBox-UEFI.cmd** uses a dedicated offline EFI64 VM with 4096 MiB RAM. The 4 MiB video memory setting kept the tested firmware within display limits at 1280 by 800. Larger video memory selected unsupported 4K. Alt + C opens Calculator.

## Isolation and privacy

A short-lived ring 3 program checks each address and another checks each incoming document. Each has a private page table, a guard page between stack and input, and read-only non-executable input pages. The document checker returns a protocol code. Faults, timeouts and cross-protocol replies fail closed. Owned frames are wiped on release. Boot tests exercise write and execute faults, a two-page response, malformed data, cross-protocol rejection and recovery of the original free frame count. M4 serial counts cover the original worker set.

The kernel still handles framing, private lab TCP, desktop parsing and rendering. Tabs and desktop apps lack independent sandboxes. The guest relies on the Windows helper for TLS. A compromised host, privileged guest code or saved VM snapshot can expose session state. The resolver sees domain names and sites see the host IP. Closing tabs discards navigation references without promising secure erasure of all heap copies.

Network and extraction helpers run in separate short-lived processes. Each joins a Windows job before reading the request. Job setup failure stops the worker. The one-process and 96 MiB commit limits bound resource use. See [Windows job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information). The [job UI policy](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_ui_restrictions) also restricts clipboard access, external window handles and global desktop settings. The workers retain normal user integrity. OS-level filesystem and network isolation for extraction remains open. Python audit hooks provide defense in depth.

## Update staging

PowerShell 7.2 or newer can exercise Update-AetherStagedPackage in scripts/image-package.ps1. This offline experiment requires a signed current.pkg in a trusted local directory, a trusted public key and an external minimum generation. It serializes cooperating writers, verifies both packages and replaces the file after flushing the candidate. Temporary-key tests check wrong keys, replay, corruption, missing state, writer contention and 136 mutations.

The ZIP is unsigned. Its checksum detects copying mistakes. No bootloader consumes staged packages. A protected counter, production keys, recovery boot, power-loss testing and verified installer remain open. Restoring the directory and lowering the external minimum could roll back the staged version.

## Verification

BIOS SHA-256 is 41A40E4EA88155EE0C4321187C0F137AF0ABEAE7D5913C943409769446FFB381.
EFI SHA-256 is 6C7D1B94F45B196691B260676B44E92E06F34A4AD86E8DCC31BEB545E0EDC8D1.
Rebuilds can produce different disk identifiers.

Run from the root after setup with Python 3.11 or newer. Power off corresponding profiles first.

~~~powershell
.\dev.ps1 test
.\dev.ps1 lint
.\dev.ps1 build
.\tests\image-package.ps1
.\tests\uefi.ps1
.\tests\native-reader.ps1
python -I -S -B tests/reader_policy.py
python -I -S -B tests/worker_limits.py
python -I -S -B tests/reader_vm.py
python -I -S -B tests/reader_vm.py --stress
# Optional 40-minute test with 800 offline link navigations
python -I -S -B tests/reader_vm.py --endurance
.\dev.ps1 traffic
.\dev.ps1 privacy
.\dev.ps1 interact
.\dev.ps1 latency
~~~

These additional checks contact public services via Windows.

~~~powershell
python -I -S -B tests/virtualbox_reader.py
python -I -S -B tests/virtualbox_reader.py --youtube
python -I -S -B tests/reader_connections.py cloudflare --youtube
python -I -S -B tests/reader_connections.py google --youtube
~~~

* 60 Rust tests, six setup simulations, 13 helper policy tests including 1000 metadata mutations, Windows job checks and the EFI cold boot passed. The short offline Reader stress run acknowledged 101 synthetic pages. The 40-minute run delivered 801 synthetic pages across 800 navigations with no extra requests, including after closing and reopening Gxsink. This measures repeated document handling and process cleanup, not internet bandwidth or video playback. Both live VirtualBox tests received guest acknowledgements. Resolver tests counted Python socket events only.
* Native lab captures contained 14 frames per guest for two requests. The separate QEMU offline test detected its positive control and recorded zero guest packets in the measured session. Private restart dropped a synthetic note. Workspace interaction passed two restarts. The 4 GiB QEMU desktop passed a five-minute idle test.
* Gxsink caches line breaks by width, skips repainting hidden tab replies and checks queued UART bytes before CPU sleep. One 1600 by 900 QEMU run with 4 GiB and 20 keys measured 19.8 ms median and 24.3 ms p95 including screen capture. Host load varies. These measurements do not predict VirtualBox frame rate.
* After cargo fetch --locked in the project environment, python -I -S -B tests/locked_sources.py checked 78 cached workspace archives against Cargo.lock and compared 5018 packaged files. This excludes separately resolved build tools, extra files and vulnerability analysis.

## Hardware review still required

VirtualBox EFI passed. Local QEMU EFI did not reach the desktop. Its firmware distribution lacks the referenced settings template. BIOS QEMU tests are separate.

Keep this preview in VMs. Before physical boot, an independent reviewer must check firmware and memory maps, framebuffer bounds, exception recovery, interrupt routing, power management, disk write isolation, device DMA containment, secure boot trust and failed update recovery. No physical device or real firmware update has been tested.
