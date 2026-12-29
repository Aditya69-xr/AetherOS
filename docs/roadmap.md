# Aether roadmap

The starting point is the M11 and M12 development preview in D:\AetherOS. Use the portable VirtualBox guest for testing with 4 GiB RAM. Keep real credentials and private data out of this build. The active profile uses no Windows browser helper. Its network still depends on VirtualBox NAT.

## M11 · Finish the backend and isolate applications

| Work | Evidence needed to close it | Status |
| --- | --- | --- |
| Connection isolation | Actual guest DNS and HTTPS, rejection on invalid time, worker memory reclaimed after success and failure | Verified on VirtualBox for the tested flows |
| Network process | Move TCP into user mode, restrict packet access, recover after faults and isolate request policy. | TCP, URL policy and HTTP request construction now run in user mode. Device access and final destination checks remain privileged |
| Process isolation | Separate the UI, terminal, compositor clients and per-site renderer. Test denied file and network access, cross-process writes, fault recovery, preemption and revocation. | Partial. URL, document, parser, TCP, TLS, local VP8 and terminal text jobs run in user mode. The native build separates Gxsink, Calculator logic, Terminal and Notes into PIDs 22 through 25. Files shares Notes. Isolate per-site renderers and add trusted foreground identification next |
| Production TLS | Replace the experimental provider after compatibility and security review. Exercise hostname mismatch, invalid chains, revoked trust, clock errors and entropy failure. Verify root updates. | The freestanding provider passes positive and negative certificate tests, fixture CRL checks, injected random-source failure and a live bad-clock test. The guest also checks RTC rollback, stalls and stale connection times during a boot. Public revocation, independent entropy, signed trust updates and external review remain open |
| Browser and media | Supply threads, virtual memory APIs, timers, toolchain and library support for a maintained web engine. Start with local HTML and script conformance. Test audio output and a bounded local video decoder in isolation, then media streaming and synchronized playback. | VirtualBox plays an embedded WebM/VP8 clip in a separate process. The QEMU lab verifies eight seconds of continuous AC97 PCM separately, checking all 400 blocks. YouTube provides title and channel only |

Boot tests use an in-memory link and an invalid command to check worker recovery. Live tests cover two DNS profiles and a bad clock. Add a private virtual switch with deterministic loss and delayed responses. Retain the guest traffic capture tests for startup, typing, DNS, navigation and rejection. A separate VirtualBox test confirms three mid-handshake cancellations, worker cleanup and subsequent successful loads. Expand coverage to mid-response cancellation, repeated restarts and worker crashes. A browser session is private only to the extent demonstrated by storage, memory and traffic tests.

## M12 · Independent boot and storage

1. Check both GPT copies, FAT chains, x64 loader and kernel bytes on the generated image. The read-only checker covers this step, including unused data space, boot logging settings and file tails in the generated image.
2. The exported UEFI guest boots on a disposable virtual SATA SSD without the build tree or helper services. Read-only probes now check GPT mirrors and EFI sectors on emulated AHCI and NVMe. Both detected the capacity of a sparse 512 GiB virtual disk, reached the offline desktop and rejected divergent FAT copies. Both rejected individually checksummed headers with inconsistent disk identities. Both now traverse FAT12 directories and stream the nested EFI loader and root kernel, comparing byte counts and CRC32 with the built files. Next, implement runtime block access, a general filesystem service and crash recovery. Add hardware inventory, USB input and network drivers for a named physical test machine.
3. The [journal lab](device-lab.md#interrupted-writes) exercises writes, flushes, interruption before commit and fallback after corruption on both virtual controllers. Expand to more interruption points, device failures and signed rollback-resistant updates. Verify that unrelated disks remain untouched. Add an encrypted user volume with a reviewed key management design.
4. Test a dedicated spare SSD only after identifying the target by model, size and serial and verifying recovery media. Rebuild the partition layout for the actual device capacity. The small VM image is unsuitable for direct installation.

## M13 · Privacy and resilience

The first pass clears owned browser, terminal, note and RAM file buffers on replacement or disposal. The native full reset now tears down both foreground and parked app processes. Test builds verify frame wiping and fault recovery. Audit remaining temporary copies, screen caches and crash paths. Review application permissions, broker decisions, parser fuzzing, locked dependencies, storage residue and update verification. The ordinary browser view now keeps TCP and resolver details in the inspector. Keep warnings visible. Disable unsolicited connections. Keep network traces outside distributions. Record findings and retest each fix. Network operators, sites, the host and privileged malware may still observe activity.

## M14 · Reliability and capacity

Run the short native smoke test with python -I -B -S tests/internet.py --uefi --switches. It cycles ten times through Gxsink, Notes and Terminal and checks for a matching kernel heap reading at the initial desktop and after two confirmed resets. Timing begins before VBoxManage input injection and ends when the harness observes the guest foreground marker after presentation. Host overhead is included. Three heap readings cannot rule out transient leaks, physical page residue or long-term growth.

Run a 24-hour workload on 4 GiB with an idle baseline, typing, window movement, repeated page loads, network interruptions and task recovery. Record crashes, frame times, input latency percentiles, memory growth and open handles. Compare with the same workload on the previous build. Report the actual display mode and VM settings.

Treat 1,000 local accounts and 1,000 simultaneous service clients as separate tests. First implement user identities, per-user storage and permissions. Exercise a guest loopback service locally, then test concurrent clients on a private virtual network. Measure latency, throughput, failures and recovery under increasing load. A loopback-only service cannot serve remote clients. No public service or 1,000-client capacity has been demonstrated.
