# Aether roadmap

The starting point is the M11 native preview in D:\AetherOS. Use the portable VirtualBox guest for testing with 4 GiB RAM. Keep real credentials and private data out of this build. The active profile uses no Windows browser helper. Its network still depends on VirtualBox NAT.

## M11 · Finish the backend and isolate applications

| Work | Evidence needed to close it | Status |
| --- | --- | --- |
| Connection isolation | Actual guest DNS and HTTPS, rejection on invalid time, worker memory reclaimed after success and failure | Verified on VirtualBox for the tested flows |
| Network process | Move TCP into user mode, restrict packet access, recover after faults and isolate request policy. | TCP, URL policy and HTTP request construction now run in user mode. Device access and final destination checks remain privileged |
| Process isolation | Separate the UI, terminal, compositor clients and per-site renderer. Test denied file and network access, cross-process writes, fault recovery, preemption and revocation. | Partial. URL, document, parser, TCP, TLS and local VP8 tasks run in user mode |
| Production TLS | Replace the experimental provider after compatibility and security review. Exercise hostname mismatch, invalid chains, revoked trust, clock errors and entropy failure. Verify root updates. | Replaced the prerelease provider. Guest certificate and negative clock tests pass. The freestanding ring port, entropy source and update path need review |
| Browser and media | Supply threads, virtual memory APIs, timers, toolchain and library support for a maintained web engine. Start with local HTML and script conformance. Test audio output and a bounded local video decoder in isolation, then media streaming and synchronized playback. | VirtualBox plays a local VP8 clip in a separate process. The QEMU lab verifies AC97 PCM output separately. YouTube provides title and channel only |

Boot tests use an in-memory link and an invalid command to check worker recovery. Live tests cover two DNS profiles and a bad clock. Add a private virtual switch with deterministic loss and delayed responses. Retain the guest traffic capture tests for startup, typing, DNS, navigation and rejection. Add cancellation mid-handshake, repeated tab closure and worker crashes. A browser session is private only to the extent demonstrated by storage, memory and traffic tests.

## M12 · Independent boot and storage

1. Check both GPT copies, FAT chains, x64 loader and kernel bytes on the generated image. The read-only checker covers this step.
2. The exported UEFI guest boots on a disposable virtual SATA SSD without the build tree or helper services. Read-only probes now check GPT mirrors and EFI sectors on emulated AHCI and NVMe. Both rejected individually checksummed headers with inconsistent disk identities. Both now stream the kernel from FAT12 and report its byte count and CRC32 for comparison with the build. Next, implement runtime block access, general directory traversal and crash recovery. Add hardware inventory, USB input and network drivers for a named physical test machine.
3. Exercise writes, flushes, power loss, recovery and signed rollback-resistant updates on disposable disk files. Verify that unrelated disks remain untouched. Add an encrypted user volume with a reviewed key management design.
4. Test a dedicated spare SSD only after identifying the target by model, size and serial and verifying recovery media. Rebuild the partition layout for the actual device capacity. The small VM image is unsuitable for direct installation.

## M13 · Privacy and resilience

Review application permissions, broker decisions, parser fuzzing, locked dependencies, storage residue, crash logs and update verification. Disable unsolicited connections. Keep network traces outside distributions. Record findings and retest each fix. Network operators, sites, the host and privileged malware may still observe activity.

## M14 · Reliability and capacity

Run a 24-hour workload on 4 GiB with an idle baseline, typing, window movement, repeated page loads, network interruptions and task recovery. Record crashes, frame times, input latency percentiles, memory growth and open handles. Compare with the same workload on the previous build. Report the actual display mode and VM settings.

Treat 1,000 local accounts and 1,000 simultaneous service clients as separate tests. First implement user identities, per-user storage and permissions. Exercise a guest loopback service locally, then test concurrent clients on a private virtual network. Measure latency, throughput, failures and recovery under increasing load. A loopback-only service cannot serve remote clients. No public service or 1,000-client capacity has been demonstrated.
