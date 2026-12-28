# Aether roadmap

The starting point is the M11 native preview in D:\AetherOS. Use the portable VirtualBox guest for testing with 4 GiB RAM. Keep real credentials and private data out of this build. The active profile uses no Windows browser helper. Its network still depends on VirtualBox NAT.

## M11 · Finish the backend and isolate applications

| Work | Evidence needed to close it | Status |
| --- | --- | --- |
| Connection isolation | Actual guest DNS and HTTPS, rejection on invalid time, worker memory reclaimed after success and failure | Verified on VirtualBox for the tested flows |
| Network process | Move socket state, TCP and request policy out of kernel privilege. Keep device access behind bounded packet queues. Reject unexpected destinations, oversized messages and stale handles. Restart after a fault without losing the desktop. | Next |
| Process isolation | Separate the UI, terminal, compositor clients and per-site renderer. Test denied file and network access, cross-process writes, fault recovery, preemption and revocation. | Partial. URL, document, parser and TLS tasks already run in user mode |
| Production TLS | Replace the experimental provider after compatibility and security review. Exercise hostname mismatch, invalid chains, revoked trust, clock errors and entropy failure. Verify root updates. | Open |
| Browser and media | Supply threads, virtual memory APIs, timers, toolchain and library support for a maintained web engine. Start with local HTML and script conformance. Test audio output and a bounded local video decoder in isolation, then media streaming and synchronized playback. | Open. YouTube provides title and channel only |

The first network process test should run over a private virtual switch with fixed responses. Only after the destination and permission checks pass should the same service handle the public profile. Retain the guest traffic capture tests for startup, typing, DNS, navigation and rejection. Add cancellation mid-handshake, repeated tab closure and worker crashes. A browser session is private only to the extent demonstrated by storage, memory and traffic tests.

## M12 · Independent boot and storage

1. Check both GPT copies, FAT chains, x64 loader and kernel bytes on the generated image. The read-only checker covers this step.
2. Boot a disposable virtual SSD without the build tree or helper services. Implement read-only discovery for the selected controller, then test reads and bounds against known data. Add hardware inventory, USB input and network drivers for a named physical test machine.
3. Exercise writes, flushes, power loss, recovery and signed rollback-resistant updates on disposable disk files. Verify that unrelated disks remain untouched. Add an encrypted user volume with a reviewed key management design.
4. Test a dedicated spare SSD only after identifying the target by model, size and serial and verifying recovery media. Rebuild the partition layout for the actual device capacity. The small VM image is unsuitable for direct installation.

## M13 · Privacy and resilience

Review application permissions, broker decisions, parser fuzzing, locked dependencies, storage residue, crash logs and update verification. Disable unsolicited connections. Keep network traces outside distributions. Record findings and retest each fix. Network operators, sites, the host and privileged malware may still observe activity.

## M14 · Reliability and capacity

Run a 24-hour workload on 4 GiB with an idle baseline, typing, window movement, repeated page loads, network interruptions and task recovery. Record crashes, frame times, input latency percentiles, memory growth and open handles. Compare with the same workload on the previous build. Report the actual display mode and VM settings.

Treat 1,000 local accounts and 1,000 simultaneous service clients as separate tests. First implement user identities, per-user storage and permissions. Exercise a guest loopback service locally, then test concurrent clients on a private virtual network. Measure latency, throughput, failures and recovery under increasing load. A loopback-only service cannot serve remote clients. No public service or 1,000-client capacity has been demonstrated.
