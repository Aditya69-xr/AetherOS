# Aether M11 and M12 regression review

M13 remains on hold. This development preview is suitable for disposable VM tests. Keep credentials and private data out of it.

## Earlier milestones

* M1 through M4. The offline QEMU checks covered boot, graphics, input, window interaction, private restarts, note persistence and zero guest packets in the offline capture. EFI64 also reached the desktop with the isolation checks enabled. The offline keyboard run at 1600 by 900 measured 48.6 ms median and 58.4 ms p95 over 20 inputs including screen capture. This is a single host measurement.
* M5 through M8. Checked local navigation, legacy reader policy and process limits, the guest network lab with streaming, checksum, oversized, short and invalid input, and the switch to native HTTPS. The Windows-assisted Reader remains a separate profile.
* M9 and M10. The signed update harness covered 136 mutations, old and repeated versions, wrong keys and invalid lengths. Physical update installation and recovery remain open. These tests cover the current implementation and selected regressions across milestones. They do not certify historical builds or rule out malware.

## M11

* A native Gxsink tab can run a short local JavaScript command. The isolated worker is newly created for each invocation. The user interface checks output lengths and printable characters. Offline profiles decline the service. The guest stopped an infinite loop and then displayed 456 for the next calculation. No guest traffic appeared during the local command checks.
* The Rust suites passed 93 tests. Formatting, lint, the three additional kernel profiles and six setup simulations passed. The offline dependency check matched 111 Rust archives and 6499 files. The 19 JavaScript inputs passed pinned checks and both generated headers reproduced. Upstream warns about ATOM_ALIGN during generation. It caps the property hash table size in mquickjs_build.c. No alignment settings were changed.
* Native HTTPS tests covered EFI64 and BIOS, resolver selection, invalid certificate time, cancellation, worker reclamation and privacy resets. The four traces contained 4, 4, 1 and 9 expected TLS connections respectively. Captures cover only those guest test windows.
* Gxsink is a text browser. A maintained full browser engine, DOM, page scripting, per-site renderers and synchronized network media remain open. YouTube requests fetch title and channel only. Local VP8 playback and separate AC97 PCM diagnostics do not establish streaming support.
* TLS 1.3 is experimental. Public revocation handling, signed root maintenance, independent entropy, trusted time and external security review remain open.

## M12

* Guest validation now checks the protective MBR, GPT reserved bytes, disk and EFI partition identifiers and the FAT offset. The image preflight rejected 20 mutations. Both emulated controllers rejected stray metadata in a second MBR slot, a mismatched GPT mirror, a divergent FAT and ambiguous devices.
* QEMU AHCI and NVMe booted the standard and relocated 512 GiB sparse test layouts. The audio test checked 400 buffers. The journal lab passed 14 disposable image cases including interrupted writes and invalid layouts. The distributed VM omits that write experiment.
* The portable VirtualBox SATA image round-tripped through VDI, played the local clip and opened example.org after a cold boot. No physical disk was written. The only enumerated SSD was the Windows system drive. Hardware boot, installation, secure boot, driver coverage and recovery still require independent hardware testing.

See [native test commands](native-internet.md) and [the milestone roadmap](roadmap.md).
