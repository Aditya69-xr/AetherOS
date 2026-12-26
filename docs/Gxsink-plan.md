# Aether OS and Gxsink
## Desktop and browser design for review

**25 December 2026 · Aether 0.3.0 · baseline 83be6dc · implementation approved · see [0.4 status](release-04.md)**

**Recommendation.** Ship the display, memory and terminal improvements as the first usable increment. Keep Aether offline while adding isolated user processes. Evaluate WPE WebKit first for a native browser, with Chromium as the security comparison. Neither is approved for an Aether release yet. Use **Gxsink** as the working name.

The target is a responsive developer workspace in **1 GiB**, with room for heavier work in **2 GiB**. These are guest profiles. A Windows machine hosting QEMU needs additional memory. A browser tab limit and minimum browser RAM must come from measurement. Choose fewer tabs or refuse a page before weakening process isolation.

## What actually runs

I inspected the local source and existing boot image. I used disposable QEMU snapshots and a blank test notes volume for the three memory checks. The user notes were excluded from the guest tests. The project moved to `D:\AetherOS`. All 20,786 files matched by SHA-256 before testing. The original path is a junction. A separate pre-move backup remains at `C:\workspace\AetherOS.verified-move-83be6dc` because automated review blocked its removal. Windows access to both copies is restricted to the owner account, SYSTEM and administrators. Both still contain the old unencrypted note format.

| Area | Evidence at the baseline | Implication |
| --- | --- | --- |
| Platform | `kernel/src/main.rs`, `kernel/Cargo.toml`, `xtask/src/vm.rs` · Rust, no_std, x86_64-unknown-none, BIOS, one emulated TCG CPU | Windows runs QEMU. Aether has no Windows or Linux application ABI. |
| Execution | One kernel event loop with interrupts. No thread scheduler, independent processes, user-mode ELF loader, syscall ABI or per-process virtual memory. | Opening several windows still shares one privileged address space. No safe place to execute web content. |
| Memory | `kernel/src/arch/x86_64/memory.rs` and `crates/memory` · 4 KiB frames, supervisor heap with guard pages and NX, 24 MiB fixed heap. The pool covers 4,096 × 64 × 4 KiB. | Allocator coverage ends at the first GiB. Free frames cannot automatically grow a heap. |
| Display | `xtask/src/image.rs` requests a minimum mode. The observed output is 1280×720. GTK scales to fit. The host reported 1920×1080 at 144 Hz. | The monitor refresh rate says nothing about delivered guest frames per second. The current test coordinates assume 1280×720. |
| Graphics and input | `crates/desktop/src/view.rs`, `crates/framebuffer`, `devices.rs` · software graphics, atlas fonts, PS/2 and ~100 Hz timer. Pointer and clock have partial paths. Edits and dragging redraw the whole scene. | A likely source of lag. No measured frame-time distribution yet. |
| Terminal | `crates/desktop/src/lib.rs` · built-ins, 80-byte command, 64 output records and one recalled command per workspace. | No PTY, shell jobs, native compiler or Git in Aether. Closing the window keeps state in RAM. The layout record omits commands. |
| Storage | `crates/notebook/src/lib.rs` and `disk.rs` · private-format IDE disk for three bounded ASCII notes and layout. Two generations with checksums. | No VFS, filesystem permissions or encryption. Old text can remain. A checksum detects corruption and provides no secrecy. |
| Network and runtime | QEMU uses `-nic none`. No guest TCP/IP stack, DNS, sockets, TLS, entropy service, certificate store, trusted wall clock, libc, platform Rust std or browser engine was found. | Host libraries and Cargo dependencies do not supply guest services. Networking stays off during this design phase. |

### Three fresh boots from D

| Assigned guest RAM | Usable frames reported at boot | Free after heap mapping | Boot result |
| --- | ---: | ---: | --- |
| 256 MiB | 250.12 MiB | 226.07 MiB | Ready at 1280×720 |
| 1 GiB | 1018.12 MiB | 994.07 MiB | Ready at 1280×720 |
| 2 GiB | 1018.25 MiB | 994.19 MiB | Ready at 1280×720 |

These values come from the kernel's MEMORY_OK line before desktop allocation. They measure physical page accounting. They cannot establish total desktop use, host overhead, lag or sustainable browser workloads. The two larger boots expose the allocator limit.

## Desktop direction

![Build workspace concept with Terminal, split panes and Notes](Aether-Build-concept.png)

*Design mockup only. The version 0.3.0 desktop is unchanged.*

**Build** opens with Terminal as the primary surface and an optional Notes pane on the right. **Study** keeps Notes prominent. **Focus** hides extra chrome. Keep the three shortcuts, dock and mouse controls people already know. Use the existing triangular mark, a quiet ink background, restrained mint for focus and amber for warnings. Use high-contrast text, visible keyboard focus, a distinct monospace terminal face and consistent 8 px spacing. No mandatory animation, blur, live wallpaper or GPU.

**Pixels.** Try 1600×900 windowed at 1:1 and 1920×1080 fullscreen at 1:1 on this display. Keep 1280×720 as a fallback. Probe actual firmware modes and display the resulting dimensions. A requested mode is a preference until the boot log confirms it. Prefer font scaling and re-rasterised glyphs over stretching the finished desktop. Replace hard-coded scripted clicks with geometry-derived positions.

**Responsiveness.** Queue input promptly, coalesce pointer movement without dropping clicks or keys, redraw damaged rectangles and cache the wallpaper and glyphs. Track old and new bounds for moves, resize, shadows and obscured windows. Use two bounded 32-bit surfaces where practical. At 1600×900 those use about 11 MiB together, at 1920×1080 about 15.8 MiB. At 60 full redraws a second the latter would require about 475 MiB/s for a single complete copy, before rendering and virtualisation. Measure before adding buffers.

**Acceptance targets, still untested.** Aim for 60 updates/s while dragging when feasible. Test a 30 Hz fallback if emulation cannot sustain it. Target p95 input-to-visible-change within 50 ms during typing on the reference machine. Compare five runs per mode and RAM profile after a 60-second idle warmup. Report median, p95, worst pause, dropped input, guest committed pages, heap peak and QEMU host working set separately. Report guest paint time separately from end-to-end latency. Use a time-stamped host input and scanout harness, and account for its sampling overhead. Keep a low-memory regression run at 256 MiB. Aim for ≤384 MiB idle desktop and ≤768 MiB under Notes, Files and Terminal on the 1 GiB profile, without swap. Browser budgets need separate measurements.

### Terminal interaction design

| Workflow | Proposed behaviour |
| --- | --- |
| Quick start | Alt+T opens Terminal. Ctrl+Shift+P searches commands with descriptions. Tab completes a built-in or accessible path. Show working directory, last exit status and active pane. |
| Editing | Arrow, Home, End and word navigation. Ctrl+R searches this tab’s in-memory history. Ctrl+L clears the view. A separate **Forget session** command clears scrollback, history, search, command buffer and private clipboard. |
| Multitasking | Ctrl+Shift+T creates a tab. Ctrl+Shift+D splits. Keyboard focus cycles panes. Ctrl+Shift+W closes a pane with confirmation for a running job. Make bindings remappable. Test Windows and QEMU interception. |
| Text | Ctrl+Shift+C/V for selection and paste, Ctrl+C for interrupt once process signals exist. Confirm multiline or control-character paste, never submit it automatically. No automatic host clipboard bridge. |
| Privacy and safety | History is per tab, capped and memory-only. Provide a sensitive input mode with no echo or history. Closing a session discards its state. No screen contents in layout or diagnostics. Block clipboard-setting escapes, unsafe title changes and automatic link opens. Bound and fuzz the escape parser. |
| Later shell | Separate the terminal emulator from the shell. Add UTF-8, PTYs, jobs, pipes, environment variables, exit status and file completion after the kernel can enforce process and file permissions. Advertise developer tools only when real binaries run. |

A concept illustration may show future commands such as Git. It is a design proposal. Windows-style discoverability and familiar Unix keyboard habits should remain useful without a mouse.

## Choosing an engine

No candidate can safely load an untrusted site on Aether today. The ranking is an engineering assessment of the work still required. It is not a benchmark. The licence column describes the main project. Check the exact version, embedded libraries, artwork, codecs, trademarks, source and notice obligations before distribution.

| Candidate | Port to Aether | Security and compatibility | Maintenance and main licence |
| --- | --- | --- | --- |
| [Chromium / Blink](https://www.chromium.org/Home/chromium-security/site-isolation/) | Very high cost. Requires a platform layer, process launcher, sandbox, IPC, threads, V8, graphics and native toolchain. | Strong desktop reference for site isolation and broker checks. Nothing automatically provides those controls on a new OS. | Large dependency graph, frequent upstream merges and emergency patch work. [BSD-style, three clauses](https://chromium.googlesource.com/chromium/src/%2B/main/LICENSE) plus third parties. |
| [Gecko / Firefox](https://firefox-source-docs.mozilla.org/dom/ipc/process_model.html) | Very high. Needs a Gecko platform backend, runtime, IPC, graphics, networking and OS sandbox. | [Fission](https://blog.mozilla.org/security/2021/05/18/introducing-site-isolation-in-firefox/) is a useful reference for cross-site frames. The full security model must survive a native port. | Large C++ and Rust build, frequent security updates. [MPL 2.0 for Mozilla product code](https://www.mozilla.org/en-US/MPL/license-policy/) with other components. |
| [WebKit / WPE](https://wpewebkit.org/developers/) | High. Best first study for an embedded UI. WPE targets embedded Linux. Aether still needs platform services, graphics, libraries, IPC and process sandbox support. | [Separate web and network processes](https://docs.webkit.org/Deep%20Dive/Architecture/WebKit2.html) and a [site isolation design](https://docs.webkit.org/Deep%20Dive/SiteIsolation.html). Verify every cross-site frame on the exact port. Do not assume WPE enables it by default. | Track upstream and maintain the platform backend. [LGPL and BSD portions](https://webkit.org/licensing-webkit/). Review relinking and source obligations. |
| [Ladybird](https://github.com/LadybirdBrowser/ladybird) | High. Needs platform and runtime ports for the UI, JS, network, IPC and decoding. | Upstream describes a developer pre-alpha and per-tab renderer sandbox. Tab separation alone does not demonstrate cross-site frame isolation. | Rapid design changes create port churn. [BSD 2-Clause](https://raw.githubusercontent.com/LadybirdBrowser/ladybird/master/README.md). |
| [Servo](https://servo.org/) | High. Rust embedding fits our preference but still needs std, OS threads, graphics, IPC and foreign dependencies. | [Multiprocess mode](https://book.servo.org/design-documentation/architecture.html) is valuable. Require separate evidence for site locks, sandboxing, standards and security patch coverage. | Interesting research candidate. Budget for integration changes and missing features. [MPL 2.0](https://raw.githubusercontent.com/servo/servo/main/LICENSE). |
| [NetSurf](https://www.netsurf-browser.org/about/) | Relatively lower for simple local documents. Still needs a C runtime, frontend, fonts, graphics and libraries. | [Limited JavaScript coverage](https://www.netsurf-browser.org/documentation/progress.html). No demonstrated fit for the required isolated, full developer browser. | Smaller surface but filling the compatibility and isolation gaps ourselves would be high risk. [GPL version 2 with an OpenSSL exception](https://www.netsurf-browser.org/about/licence). |

**Decision rule.** Evaluate a pinned maintained WebKit release using trusted fixtures on a supported platform first. Measure memory on identical workloads and record which upstream guarantees depend on Linux. Compare with a supported Chromium configuration. Prototype the Aether backend only if a maintained path to site isolation and security updates is credible. If the native backend cannot separate cross-site frames, keep it offline, reassess Chromium or defer browsing. Never use a single-process build or turn off a sandbox to meet a RAM goal. Do not write our own HTML, JS engine, TLS implementation or cipher.

## Security boundary and platform prerequisites

Aether's offline desktop can be useful before the browser is viable. Browser work must never put web parsers inside the kernel. New Aether services and the Gxsink shell should use memory-safe Rust with small reviewed bindings to the selected engine.

| Required platform work | Minimum proof before untrusted content |
| --- | --- |
| Threads, preemption, user mode, per-process page tables and faults, bounded resource accounting | Two user programs run independently. A crash, out-of-memory condition or illegal access kills only the offender. Enforce W^X, NX, guards, zeroed pages on reuse and randomised placement after a trustworthy entropy source is available. |
| ELF, user ABI, timers, locks, TLS for thread-local storage, memory mapping, runtime and toolchain | Test normal signals, timeouts, cancellation, process teardown and clean handle inheritance. Provide only the POSIX/libc, Rust std and C/C++ support needed by the chosen port. Keep JIT off until a reviewed W^X-compatible path exists. |
| Capabilities, IPC, shared surfaces, compositor, input focus, VFS and file picker | Deny inherited files and sockets. Validate message sizes, handle rights and buffer bounds. Revoke on navigation. Confirm background windows cannot intercept another app's keyboard or pixels. |
| Randomness, trusted time, certificate roots, key storage and authenticated updates | Block network and vault creation if secure randomness is missing. Refuse certificate decisions with unusable time. Validate signed metadata, expiry and rollback state. Document Windows host trust. |
| Driver, networking and resolver | Only the network service holds network authority. Default-deny both IPv4 and IPv6. Test in an isolated virtual network before any external browsing. |
| Storage and lifecycle | Separate encrypted storage from ephemeral memory. No web data in persistent layout, crash telemetry, thumbnails, logs or swap. Test clean exit, forced exit, crash and reboot. |

### Gxsink process design

```text
Trusted keyboard, pointer and compositor
                │
          UI and policy broker ─── permission and file chooser
                │                  vault service, locked by default
                │                  download broker, quarantine only
     bounded, validated IPC
        ├── renderer for site A ── isolated, no files or sockets
        ├── renderer for site B ── includes cross-site iframes
        ├── sandboxed image and font decoders
        ├── network service ── resolver, TLS and explicit proxy route
        └── local developer tools ── scoped to the inspected tab

Separate signed updater ── verifies packages and trusted versions
```

The UI owns the address bar, consent and security indicators. A broker assigns the navigation identity, site, origin and partition. A renderer cannot choose its own identity. Recheck redirects, worker creation, popup relationships, inherited origins, object URLs and cross-site frame swaps. Drop stale handles before process reuse. Keep privileged browser pages in separate processes. No unrestricted shared memory. Use per-process CPU, memory, message and surface limits.

**Browser surface.** A compact tab bar sits over an address field with a readable host, a site-controls button and a plain-language session indicator. A new tab is local and blank. Typing does not send suggestions. A permissions sheet lists active grants, storage and blocked requests with a one-click revoke action. The network panel distinguishes Offline, Direct HTTPS and Proxy required. It must read actual policy state. Never display a universal “safe” or “anonymous” badge.

## Threat model

Protect passwords, bookmarks, browsing activity, project files, terminal contents, permissions and update integrity. Assume any site, third-party frame, renderer output, downloaded file, DNS reply and IPC payload may be hostile. Trust the kernel, minimal brokers, explicitly selected trust roots and Windows host while testing.

| Adversary | Proposed defence and required proof | Remaining exposure |
| --- | --- | --- |
| Malicious page or compromised renderer | Site-locked processes, sandbox, strict [same-origin policy](https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Same-origin_policy), [CSP](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CSP) and [CORS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/CORS). Run local multi-origin fixtures, including nested frames, workers and redirects. Test denied file and socket operations. | A site sees information deliberately supplied to it. Engine, broker and kernel bugs remain possible. |
| Hostile access point, DNS operator or proxy | Encrypted resolution, strict TLS checks, [HSTS](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Strict-Transport-Security), HTTPS-only and fail-closed routing. Simulate wrong host, expired chain, DNS outage, route loss and captive portal. | Operators can see some endpoints, timing and volume. The selected resolver sees queries. A hostile network can deny service. |
| Trackers and fingerprinting | Block third-party cookies and known trackers, partition site state, standardise visible properties and check for linked identifiers across two top-level sites. | Login, first-party identifiers, server logs, link decoration and unusual device traits can still correlate visits. |
| Malicious extensions, files and sites requesting permissions | Disable extensions initially. Quarantine downloads, require an explicit destination and never launch automatically. Deny sensitive APIs by default. Test redirects, path escapes, file collisions and revoked grants. | A person can still share secrets, approve a deceptive prompt or open a dangerous file outside the browser. |
| Stolen powered-off device | Opt-in encrypted vault with a separate unlock secret. Test wrong passphrase, tampering, recovery, and power loss. No sensitive plaintext fallback. | Weak passphrases, old plaintext images, backups, unlocked sessions, host pagefiles and snapshots remain concerns. |
| Malicious update or compromised mirror | Signed packages, separate verification, version floor, metadata expiry and key rotation. Test stale, mixed, unsigned and corrupted packages. | Compromised signing authorities, a replaced boot image or rollback of the entire VM require stronger trust anchors. |
| Hostile terminal output or inspector target | Sandbox terminal client and developer tools, treat text and protocol messages as untrusted, mask credentials and limit clipboard operations. | A compromised host or privileged debugger can read the session. A user can voluntarily paste a secret. |

**Honest privacy promise.** Design for no default persistent local browsing history, no unsolicited traffic and clearly visible, consented exceptions. No browser can force remote sites or networks to forget a visit. A compromised OS, hypervisor, physical surveillance, live memory capture, forensic recovery from earlier plaintext copies and global traffic correlation are outside this guarantee. [Mozilla's private browsing explanation](https://support.mozilla.org/en-US/kb/private-browsing-use-firefox-without-history) describes the local and network distinction.

## Privacy and security requirements as tests

These are proposed requirements. None of the browser protections below have been implemented or certified. A failing or unmeasurable requirement blocks the affected feature. Use local fixtures and synthetic secrets. Tests should never collect actual user activity.

| ID | Required behaviour | Evidence needed for release |
| --- | --- | --- |
| P01 | No telemetry, accounts, analytics, bundled ads, automatic search suggestions, prefetch, external new-tab assets or silent update checks. Only requested browsing and consented services may connect. | Record the whole virtual NIC externally from boot, including IPv4, IPv6, DNS and UDP. Empty allowlist at rest. Any unexpected packet, including discovery traffic, fails the test. |
| P02 | No disk-backed browsing history, cookies, cache, form state, recently closed tabs, service workers, thumbnails or URL-bearing logs by default. Session cookies and navigation stay in RAM. On last private window close, destroy the whole session, including DNS and TLS caches. | Visit synthetic canary URLs. After normal exit, renderer crash, browser kill and guest restart, check a fresh profile, persistent images, journals, logs, crash outputs and snapshots under test control. Verify no reappearing state. Block sensitive pages from guest swap and dumps. State the limits of host observation. |
| P03 | Block third-party cookies and tracker requests with a local versioned rule set. Partition cookies, local storage, IndexedDB, workers, caches, DNS, connections, authentication, TLS tickets and other mutable state by session, top-level site and embedded origin. Preserve the trusted HSTS preload list. | Use two top-level sites embedding the same third party. Test partition separation through redirects, workers, connection reuse and cache hits, including after permissions change. Test known blocked trackers and broken-site handling. See [state partitioning](https://developer.mozilla.org/en-US/docs/Web/Privacy/Guides/State_Partitioning). |
| P04 | Limit canvas and audio readback, expose a common font set and coarse timer/screen values, deny WebGL by default until a restricted profile is validated. Avoid a stable per-install privacy identifier. | Compare scripted API outputs across virtual hardware, sessions and sites. Measure compatibility and uniqueness. An unusual browser can still stand out. |
| P05 | Deny camera, microphone, location, clipboard and notifications without a trusted user action and a visible grant. Scope grants to origin and session, with a one-use option. | Test third-party frames, background tabs, fake prompts, navigation, expiry and immediate revocation. No API may activate a device after revocation. |
| P06 | Use a maintained audited TLS library and supported validation stack. HTTPS only, TLS 1.3 preferred, floor 1.2, no insecure exceptions. Verify hostname, chain, time and roots. Enforce HSTS, mixed-content rules and [secure cookie semantics](https://developer.mozilla.org/en-US/docs/Web/Security/Practical_implementation_guides/Cookies). | Run positive and negative [TLS fixtures](https://datatracker.ietf.org/doc/html/rfc9325), including old versions, expiry, wrong host, untrusted issuer, downgrade redirects and missing time. Require a documented dependency audit for the pinned versions. |
| P07 | Use [encrypted DNS](https://datatracker.ietf.org/doc/html/rfc8484) to an explicitly chosen resolver with authenticated bootstrap. No plaintext fallback or speculative DNS. Disable WebRTC and direct ICE, STUN and TURN paths initially. | Capture traffic when resolver certificates, bootstrap and IPv6 routes fail. Check that peers get no local or alternate IP candidate. Test workers and subframes. See [WebRTC address exposure](https://www.rfc-editor.org/rfc/rfc8828). |
| P08 | Optional proxy-required mode has a single permitted SOCKS5 endpoint. Send hostnames through the proxy for remote resolution. Never send direct DNS, DoH, QUIC, WebRTC or destination traffic around it. Deny direct fallback during failure, startup and switching. | Disconnect the proxy before and during requests. Require a visible error and zero direct packets on every interface. A proxy can observe metadata. [Tor Project guidance](https://support.torproject.org/tor-browser/security/using-tor-with-other-browsers/) advises against substituting another browser for Tor Browser. |
| P09 | Persist bookmarks, credentials and saved notes only by explicit request to an encrypted vault. Use a reviewed library's [Argon2id](https://datatracker.ietf.org/doc/html/rfc9106) password derivation with a fresh salt and measured work factor, plus library-managed [authenticated encryption](https://doc.libsodium.org/secret-key_cryptography/aead). Never store a raw unlock key on disk. Lock on session end. | Benchmark unlock time and RAM on both profiles. Check wrong keys, ciphertext damage, version handling, nonce management, interrupted writes, key clearing and locked access. Never silently fall back to plaintext. Existing notes require opt-in migration on a copy and an explicit backup retention decision. |
| P10 | Downloads remain quarantined, non-executable and outside renderer access. No automatic opener, preview, unpacking or launch. Explicit exports disclose that another app or volume can retain a copy. | Test unexpected MIME types, path traversal, existing filenames, link substitution, cancellations and low disk space. Verify no child process or unrequested network action results. Extension installation stays unavailable. |
| P11 | Use a maintained [TUF](https://theupdateframework.io/docs/security/) implementation for signed metadata and payloads. Separate offline root authority from release signing. Require monotonically trusted versions, expiry, atomic install and verified recovery above the security floor. | Test invalid signatures, wrong hash, expiry, interrupted install, mixed releases, downgrade and root rotation. Offline import or user-initiated checks only. Full VM rollback resistance requires independent trusted state. Without it, make no such claim. |
| P12 | Apply site isolation, origin checks, CSP, CORS, secure redirects and strict IPC identity to normal and developer sessions. Sandbox failures block the session. | Run relevant Web Platform Tests plus local nested-frame, sandboxed-document, popup, worker and process-crash tests. Assert different process identities for cross-site frames. Test denied file, raw device, socket and privileged IPC access with a disposable test component. |

### Developer tools

Local-only, separate process with one revocable capability for an explicitly inspected tab. No remote debugging port. DOM inspector, source viewer, JS console, network inspector, request editor, certificate viewer and per-site controls use the same policy and permissions as normal browsing. Evaluate JavaScript only in the selected page's context. Apply a read-only view to privileged pages. Treat displayed markup and headers as inert text.

The request editor defaults to a local preview. Replay requires user action, a fresh policy check and confirmation for state-changing methods. Scope initial replay tests to an owned loopback fixture. Never transfer credentials across origins or allow the inspector to override forbidden headers, TLS checks, cookie partitioning, CSP, CORS, proxy routing or sandbox rules. Redact secrets by default. Keep traces in bounded RAM and require a warning before export. Test revoked access, stale targets, cross-site navigation, secret redaction, closed tabs and blocked replays.

## Milestones and stop conditions

Each milestone is a runnable increment. Split further into small tested changes when a dependency cannot fit one build. Preserve the last known-good offline image and keep the user disk separate.

| Stage | Runnable result | Pass condition |
| --- | --- | --- |
| 0 · Baseline, complete | Existing image on D, old launcher path linked, three RAM profiles booted. | File verification, guest markers, keyboard, mouse and two restarts from D. No performance or browser security claims. |
| 1 · Display and memory | Add selectable memory and display profiles, measure frame times, extend allocator coverage safely and report actual usable RAM. | 1 and 2 GiB report distinct usable totals with reserved holes intact. Test beyond 1 GiB, fallback modes, exhaustion, double-free and old 256 MiB profile. |
| 2 · Desktop and terminal | New Build layout, monospace atlas, damaged-region rendering, richer line editor, tabs, splits, command search and private history controls over built-ins. | Multi-resolution mouse and keyboard regression tests, five-run latency and memory report, clipboard boundaries and no persisted command text. |
| 3 · Process isolation | Two user-mode programs, preemption, validated ELF, limited syscalls and page permissions. | A failing program leaves the other responsive. Test guards, page ownership, invalid arguments, W^X, quotas and resource cleanup. |
| 4 · Services and real shell | Capability IPC, compositor clients, VFS, PTYs, jobs and isolated shell. | Run a local pipeline, interrupt it and reclaim all handles. Verify renderer-like clients cannot read other surfaces or arbitrary files. |
| 5 · Trust and storage | Entropy, trusted time, isolated vault, consented legacy import and signed offline updates. | P09 and P11 with test keys. Identify missing trust anchors before any public release. |
| 6 · Network laboratory | Driver, sockets, resolver and TLS broker on a private virtual test network. Public connectivity remains disabled. | P01, P06–P08 and independent packet capture, including resolver, proxy and link failures. |
| 7 · Engine trial | Compare supported-platform engines with identical fixtures, document OS dependencies and attempt a native isolated page using local content. | Verify the engine licence inventory, patch path, memory budget and P12. Stop at local fixtures if isolation is incomplete. |
| 8 · Gxsink private session | Browser chrome, ephemeral profiles, permissions, partitioning, downloads and local inspector. | P01–P12, developer-tool tests and all parser fuzz targets passing. Re-evaluate the 1 GiB browser goal from evidence. |
| 9 · Release review | Reproducible signed test build, recovery rehearsal and independent security review. | Resolve critical findings, publish unsupported cases and explicit privacy limits. Public browsing requires the readiness review. |

### Continuous checks

- Pin source revisions and checksums, retain lockfiles and generate a software bill of materials for native, Rust, build-time and bundled dependencies. Review licence changes, advisories and critical patch lead time. Pinning alone is insufficient. The baseline Cargo.lock is present. This review did not audit its dependency tree.
- Inventory every parser of untrusted inputs. Give each a bounded fuzz target or documented equivalent upstream coverage plus local integration fuzzing. Include ELF, IPC, terminal control sequences, disk metadata, fonts, images, network protocols, URL, HTML, CSS, JS, certificates, inspector messages, updates and vault records. Use sanitizers on supported host builds for native libraries. Replay minimised failures on Aether. Keep time and memory limits and reject missing coverage at release.
- Traffic tests use a disposable guest on an isolated virtual switch, a host-side capture and a local DNS, HTTPS and proxy fixture set. No route to the public internet. Start before boot and run past shutdown. Check packet destinations and timing against narrowly scoped expectations for each action, plus synthetic server logs to catch extra requests over an allowed encrypted connection. Include a deliberate extra connection to the fixture as a negative control. Missing capture, dropped packets or a failed negative control invalidate the run. Keep the ordinary VM network disabled.
- After each milestone record the commit and build hash, supported workload, reproducible commands, passing and failing tests, untested cases, resource measurements, residual risks and the next decision. Keep synthetic evidence free of real browsing or note contents.

**Approved sequence.** Start with stages 1 and 2, preserving the offline VM, then advance through the isolation and browser gates in order. No browser engine, networking or security feature is enabled by this document.
