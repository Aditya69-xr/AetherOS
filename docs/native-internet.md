# Aether Native · M11 preview

This edition still identifies as Aether 0.8.0. M11 is the project label for the first networked UEFI guest and portable disk. M9 update installation and M10 hardware review remain open.

## Start

Extract the portable VM and open its .vbox file with Oracle VirtualBox. Keep boot.vdi alongside it. The guest requires 4 GiB of RAM. Allow extra memory for the host. This profile was tested on VirtualBox 7.2.20 for Windows with one virtual CPU, EFI64, a UTC RTC, a CPU exposing RDRAND and the default NAT subnet. The regular profile uses IDE. The M12 virtual SSD profile uses a single 64 MiB nonrotational SATA disk on an AHCI controller. Neither profile mounts a workspace disk. The internet kernel omits the offline notes driver. Choose Power Off rather than saving the VM state.

The source bundle also contains two Windows VM launchers. Run-Aether-Independent.cmd selects the native EFI64 disk. Run-VirtualBox-Native-Internet.cmd selects BIOS. The ported firmware images are distinct from the offline desktop and legacy Windows-assisted Reader. The launchers set up virtual hardware. There is no guest browser fallback to COM2, Python, Edge or a Windows networking service. The guest still depends on the hypervisor for the virtual machine and NAT.

| Control | Action |
| --- | --- |
| Ctrl + L, type js 6*7, Enter | Run a local expression in a fresh worker |
| Ctrl + L, type example.org, Enter | Request a small HTTPS page |
| Ctrl + L, type yt jNQXAC9IVRw, Enter | Fetch the YouTube title and channel via oEmbed |
| Ctrl + M on an idle tab | Play the bundled silent VP8 sample. Space or click pauses, resumes or replays. Esc returns to the tab |
| Ctrl + D on a single idle start tab | Switch between Cloudflare and Google encrypted DNS |
| Ctrl + I | Inspect the transport |
| Alt + W, Alt + T, type net, Enter | Report the guest transport, resolver and last status without a network request |

## Boundary of this build

The reader supports small public TLS 1.3 sites using IPv4, HTTP/1.1, plain text or passive HTML. The URL limit is 96 ASCII bytes. Queries, fragments, ports, private destinations, automatic redirects, attachments and compressed content are blocked. YouTube watch links with a bare 11-character ID are normalized locally into an explicit metadata request. The guest ignores player HTML. The local JavaScript command runs separately. Streaming and YouTube playback remain unavailable. A separate offline build tests stereo PCM output. The 16 KiB body limit and simple text extraction exclude many sites. There is no form submission or cookie store. A compatible document on any accepted HTTPS path can request the restricted script profile below. A blocked or unavailable page may show a generic error. Terminal net shows a diagnostic label.

Aether owns the PCnet driver, smoltcp IPv4 and TCP stack, certificate validation and HTTP processing. The tested device is an Am79C973 at PCI bus 0, slot 3, with MAC 525400123456 and fixed NAT address 10.0.2.15/24 via gateway 10.0.2.2. Avoid bridged networking. The dedicated native build omits the COM2 Reader driver. It relies on getrandom with the CPU RDRAND backend and the UTC RTC provided by this VM. A compromised host can control both. Trust roots are embedded at build time and need maintenance.

HTTP framing, DNS answer parsing, passive HTML and YouTube metadata extraction use a separate short-lived ring 3 program. It has an RX image, private non-executable stack with guards, bounded read-only input and one non-executable output page. It receives no file or network handles. Faults and budget overruns discard its result. The kernel checks IP ranges independently and runs a separate document validation task before updating Gxsink. Kernel boot tests check incomplete, valid and rejected responses and recovery of all owned frames. Closing a pending page cancels subsequent work when the network loop sees that its request ID is gone. Previously sent traffic cannot be recalled.

Each resolver and origin connection runs rustls in its own ring 3 address space with read-only arguments, an RX image, private RW/NX data and stack, and a single 4 KiB NX mailbox. The kernel limits transfers to the current TCP socket, caps dispatches and timer slices, and wipes worker pages on release. The worker receives a snapshot of guest UTC for certificate checks. It remains trusted for the authenticity of plaintext and can use its assigned connection. A compromised worker could misrepresent the server response. Frame recovery does not prove erasure of every other copy of user data.

The gx-net worker owns IPv4, ARP, TCP and socket buffers in a separate ring 3 address space for each connection. The kernel checks Ethernet addresses, IPs, fragmentation, lengths and ports on both ingress and egress. Only the current HTTPS flow and gateway ARP can pass. This depends on the default VirtualBox gateway MAC 52:54:00:12:35:00. The worker cannot access the NIC directly. The boot test deliberately terminates a worker on an invalid command and tests the next worker with an in-memory packet sink. The scheduler contains divide and debug exceptions, tested at boot. The segment and alignment exception gates have no direct injection test.

A fresh user process checks the typed URL before a connection. The broker compares its returned hostname to the original authority. The TLS process rechecks the URL and constructs the DNS or origin request. The NIC driver, destination filter, message broker and final display copy run in the kernel. Gxsink, Terminal and Notes have distinct user processes. There is no complete per-site renderer isolation. A compromised TCP process could disrupt the assigned connection or send arbitrary data to that endpoint. The resolver can observe hostnames. The network can observe IPs and TLS server names. Sites can see the public IP. No protection against host monitoring, saved VM memory, a malicious hypervisor or a privileged guest bug is claimed. Test captures under target are local artifacts and are excluded from the release.

## Desktop supervision

In the native internet image a common executable runs in three separate ring 3 address spaces. The kernel chooses the role, page tables and service permissions. Each process has its own clipboard, workspaces, input queue delivery, drawing buffers and allocator. The switch is between full foreground views. Cross-app tiling and shared clipboard are unavailable.

| Shortcut | Process | Access |
| --- | --- | --- |
| Alt + G | Gxsink, PID 22 | Browser requests through the broker and local video. No terminal text service |
| Alt + T | Terminal, PID 24 | Private RAM files, text service and Calculator. No browser operations |
| Alt + N | Notes, PID 25 | Notes, Files and Calculator. No terminal or browser operations |

Alt + F opens Files in the Notes process. Terminal's /tmp is local to Terminal. Its sample note names do not grant read access to Notes. Use Alt + N for note text. A switch parks the old process at a frame boundary. New input goes to the foreground process. Switching away from active network or video work cancels that work. Close Calculator before switching. The screen is repainted from the incoming app on resume.

The test-only F9 shortcut in Notes and Terminal tries the browser request service. A denial should stop and restart just the calling app. The supervisor budgets faults separately and compares the freed frame count with the allocation delta for each process. Full reset checks the total free-frame count against the pre-session baseline.

The offline desktop follows the earlier kernel path. The native supervisor maps a private 32 MiB non-executable heap and an 8 MiB transfer window. It copies bounded rectangles and events while the process is stopped. The desktop cannot map the framebuffer or NIC. The supervisor checks coordinates, limits calls per frame and rejects simultaneous network and video sessions. A valid address job with an Enter event allows one request in that frame. The broker binds the URL to the job. A compromised foreground app could spoof another view or see its own input. A compromised Gxsink could still substitute an address on Enter. This is not a trusted input or display path.

### Calculator isolation

Close Gxsink with Alt + W and open Calculator with Alt + C. The desktop holds its window, routes keyboard and mouse input and draws the displayed numbers. A separate executable, gx-calc, runs in PID 23 until the calculator closes. This process owns the arithmetic, pending operation and operands. Only one calculator key is passed at a time. The kernel accepts a 48-byte reply containing two bounded display strings. It rejects other service calls and reclaims the worker on a fault. The desktop can still see or change input and output. This is a boundary around calculator logic, not a trusted path for secrets.

The fault lab sends F10 with Calculator open. It requests a desktop-only navigation operation from PID 23. The supervisor must deny it, recover the pages and accept input in a new calculator without restarting the desktop or generating a connection. The normal binary omits this injection. The offline profile uses the original in-process calculator.

### Reset and recovery

Alt + P opens the local privacy panel. When used inside Gxsink it also closes its tabs. A parked browser can retain tabs until a full reset. Clearing terminals and clipboard in the panel clears inactive processes on next resume. Ctrl + Shift + X in the privacy panel arms a full reset. Esc cancels. Enter discards unsaved work, including notes, browser state, clipboard, terminal sessions and RAM files. The supervisor revokes worker access, clears the display, wipes owned frames before releasing them and launches a fresh desktop. A crash discards the failed app state. Two automatic crash restarts are allowed per app per boot. A confirmed session reset does not consume that allowance. The separate cancellation build reads back wiped frames before release, injects a desktop trap during playback and tests a request without a grant. These tests cannot rule out residual data on kernel stacks, in device memory or on the VM host.

## Security and release gates

Use only public test material. The guest uses rustls 0.23.49 with ring 0.17.14. The compiler reports a [deprecated default provider](https://docs.rs/rustls/0.23.49/rustls/crypto/ring/fn.default_provider.html) because it lacks post-quantum key exchange. This bare-metal build uses [ring's opt-in RDRAND support](https://docs.rs/ring/0.17.14/ring/), with getrandom 0.2.17 for ring and 0.4.4 for networking. No additional independent entropy source is available. Do not infer production readiness from the package version.

Before connecting to a resolver or origin, the broker checks the RTC date, rejects backward steps and checks for lag of more than two whole seconds against elapsed PIT ticks. An active exchange also rechecks the clock after each 100 elapsed timer ticks and rejects samples more than 20 seconds past the start of the connection. When rustls requests verification time, operation 21 asks the broker for a fresh guarded UTC sample. The broker denies plaintext until the worker has requested time and checks again before publishing the origin page. A confirmed session reset preserves the clock history. A reboot loses the clock history. The VM host still controls both clocks, and the check cannot authenticate initial time or detect every forward jump.

The TLS and JavaScript workers both use floating-point register state. The scheduler saves and restores x87/SSE state in a kernel-only frame, and wipes that page on teardown. The TLS worker tests XMM15 at entry and across a yield. Boot runs a local WebPKI check using a fixture CA and leaf without private keys. It requires a valid positive control and rejection of an incorrect name, a premature or expired date and a chain outside the public root store. Only the separate test verifier trusts the fixture CA. A failed boot check stops startup.

This build uses webpki-roots 1.0.12, smoltcp 0.14.0, getrandom 0.4.4, httparse 1.10.1, heapless 0.8.0 and serde-json-core 0.6.0. See Cargo.lock for transitive versions. A local archive integrity check is not an independent security audit.

There is no production signed installer, rollback-resistant version store, encrypted persistent workspace or verified boot chain. Do not flash this image to a physical drive. Real device discovery, DMA isolation, physical storage, network adapter drivers and independent firmware review are still required. Full browsing will also need a maintained web engine, separate per-site processes, site partitioning and media support. No user disk was modified to install Aether.

## Terminal tools and process limits

Press Alt + T. Try these commands in the guest.

~~~text
echo alpha beta > /tmp/demo
wc /tmp/demo
head /tmp/demo
tail /tmp/demo
forget
~~~

The native shell selects a private RAM file and denies access to note contents. For wc, head and tail it copies up to 8192 bytes into a new ring 3 address space. Worker 21 has a read-only input mapping, RX program, private non-executable stack and no device, file or network operations. Its only result is a tagged integer containing line and word counts and two line boundaries. The desktop bounds-checks the result before slicing the original text. A rejected result displays an error. Counts remain informational. The shell and its volatile files share the Terminal process. The final copy into the framebuffer stays privileged.

## Privacy and connection cancellation

On cancellation or failure the kernel retires the TCP worker without dispatching it again. Normal completion allows a payload-free TCP reset on the assigned flow. No cancellation can undo traffic already transmitted. The separate cancellation image holds the first three resolver handshakes after ClientHello, keeping deadlines active. Ctrl + W, Esc and Alt + P each cancel one connection. The capture test requires just the ClientHello as outbound payload for each cancelled flow. A fourth cancellation holds the first authenticated origin bytes before dispatching the parser. Escape must discard them without publishing a page. Two ordinary navigations must then succeed, with all nine TCP and TLS worker pairs reclaimed. The release image omits the delay code.

The desktop uses zeroize for owned browser address buffers, page strings and links on disposal, terminal command buffers, evicted history and scrollback, clipboard replacement, discarded editor snapshots and removed RAM file contents. Entering privacy mode closes Gxsink. Unsaved notes and terminal sessions survive the privacy curtain until their own clear actions. Checks cover logical state and release paths. They do not prove erasure of every transient copy, framebuffer, disk sector, host snapshot or VM log. The guest has no anonymity guarantee.

## Additional TLS checks

The guest requires a successful pre-network self-test of a local test authority, a good revocation list, rejection of a revoked leaf and rejection of a stale list. It also exercises a disposable rustls client whose SecureRandom provider returns an error. The test requires client setup to fail. The fixtures are public DER objects, regenerated only when requested with tests/generate_tls_fixtures.py. No fixture authority enters the live trust store. Live browsing has no updated public revocation feed. These checks cannot detect a dishonest CPU or hypervisor.

## Isolated local video

Dusk Orbit is an eight-second local sample with 160 frames at 320 by 180. The release build contains a WebM remux of the original IVF sample. The incremental reader accepts arbitrary fragments and delivers complete clusters with checked lengths. Individual elements are capped at 128 KiB and the total input at 512 KiB. The embedded player passes data in 4 KiB chunks. It handles a fixed profile with finite segments, one VP8 video track, a millisecond timestamp scale and unlaced SimpleBlocks in time order. Host tests compare all 160 packets against the original IVF and exercise malformed headers and truncated inputs. See [EBML](https://www.rfc-editor.org/rfc/rfc8794.html), [Matroska elements](https://www.matroska.org/technical/elements.html) and [WebM guidelines](https://www.webmproject.org/docs/container/).

The guest never loads network media or invokes a host player. Process 20 uses the integer target, private page tables and a bounded heap. Its only service call sends a fixed sequence of 1024-pixel chunks with one 256-pixel tail per frame. The kernel checks each size, masks pixels to RGB, swaps only complete frames and stops after frame 160. A timer preemption or completed frame hands control back to the desktop. The nominal rate is 20 fps. Slow VMs may run below this rate. Pausing keeps the process alive. Closing or finishing the clip reclaims its frames.

The VP8 decoder is pinned to 0.1.3. The build verifies the package digest and adapts the standard library imports to core and alloc under target/vp8. The clip is the only input. The test in tests/portable.ps1 samples pixels at pause and completion, verifies replay and cancellation and checks physical frame recovery. The EFI traffic test covers a complete playback before any navigation. This does not qualify the codec for untrusted downloads. Remote playback still needs a maintained browser engine, streaming media demuxing, audio and video synchronization and isolation tests.

## Browser boundaries

An HTML page can propose up to six distinct short absolute HTTPS anchors with quoted attributes. The guest discards unsupported addresses and never fetches a link while parsing. Press 1 through 6 or click to preview a destination. Press Enter to submit it through the usual authorization path or Esc to cancel. Relative links, URL entities and unquoted attributes are unsupported. The controlled desktop test feeds an HTTP fixture through the native parser, document validator and desktop request queue.

The passive text extractor handles quoted tag delimiters, comments, inline text, common ASCII entities and bounded numeric references. Escaped tags remain text. It does not implement DOM, style, scripting, subresource fetching or HTML5 error recovery. Malformed input may be omitted or rejected.

The TLS worker first offers an X25519 key share. It keeps both other groups from the pinned provider, P-384 and P-256. Startup checks the full group list. Capture checks require X25519 on the first ClientHello and report retry counts. The TLS worker offers only HTTP/1.1 and disables early data and resumption. It clears transferred mailbox bytes after successful synchronous calls, sent ciphertext and discarded record buffer space. Other library, driver and host memory can still hold sensitive data.

## Validation on the preview

* 99 Rust tests passed, including desktop mailbox mutations, parser mutations, DNS aliases, numeric and private address rejection, HTTP framing, clock validation, tab cancellation and the net command. Formatting and Clippy passed. The cached source checker matched 111 archives and 6499 packaged files.
* EFI64 with Cloudflare and BIOS with Google each loaded example.com and the YouTube metadata inside the guest. The capture test requires exactly four outbound TLS connections for each two-page run and one for the bad-clock run. It checks frame recovery after each connection. The capture validator parses complete single-record ClientHellos under [RFC 8446 section 4](https://www.rfc-editor.org/rfc/rfc8446.html#section-4). It checks the exact server name, HTTP/1.1 as the sole ALPN offer, TLS 1.3 version offer, permitted cipher suite identifiers, a single correctly framed key share with no reuse in the capture, absence of early data and pre-shared keys and distinct client random fields within a run. The checker also validates outbound record boundaries and the optional second ClientHello. On this client retry path it requires the same client random, a fresh key share and the original policy. It rejects additional records after a held handshake and application records on the failed-clock trace. It assumes ordered guest payloads without retransmissions. These tests do not assess entropy quality or decrypt application records. The tests checked outbound TLS client names and ports, the paired resolver and site flows, no additional connections, and no request while typing an address. A deliberately advanced guest clock caused certificate rejection after only the resolver flow. The test restored the clock and disconnected diagnostic logging. Packet tests cover the guest adapter during the test window only.
* The guest read its EFI loader and kernel file over AHCI after firmware handoff. The test compares both byte counts and CRC32 values against the local build. The extracted SSD VDI converted back to the exact generated SATA disk hash. A fresh boot loaded example.org with disconnected COM1 and disabled COM2. The portable bundle has no Python or Windows launcher.
* In the earlier baseline the ordinary offline guest passed an empty capture test, private restart, desktop input and two restarts. A separate QEMU run measured 48.6 ms median and 58.4 ms p95 over 20 keys including capture at 1600 by 900. These are offline QEMU results. They do not measure native web latency or video performance.

* The read-only M12 preflight verifies both GPT copies, FAT12 allocation chains, the EFI executable format and equality with the local kernel build. It rejects twenty in-memory corruptions. The export checker verifies that bootloader logging stays off, the expected directories contain no extra records, and unused FAT data, file tails and partition gaps contain only zeros. It does not prove that the guest or host leaves no traces after boot. It is specific to this image layout and does not establish authenticity, Secure Boot support or SSD compatibility.

See the [roadmap](roadmap.md) for open work.

## M12 virtual SSD

The disposable image builder copies the checked 4 MiB EFI filesystem to LBA 2048, adjusts the hidden-sector count, rewrites the protective MBR, moves the backup GPT to the final sector and checks both CRCs and the kernel bytes. The remaining space is unallocated. The image is a small VirtualBox firmware test fixture. Firmware reads the boot files before the kernel starts. The internet build recognizes the VirtualBox SATA profile by scanning all 32 PCI slots on bus zero, function zero and the original IDE profile without an AHCI device. On SATA, Aether first reads 67 sectors through its own driver to check header and entry CRCs, matching GPT copies, a single fixed EFI partition and FAT12 boot metadata. It then compares the two FATs, follows the EFI and BOOT directories and reads both BOOTX64.EFI and the kernel through their cluster chains. A single bitmap detects shared clusters and loops. These checks detect structural damage and cannot authenticate the image. The offline lab tests both AHCI and NVMe on QEMU slots 5 and 11. See [device tests](device-lab.md). There is no persistent filesystem on the boot disk. Do not write this image to physical media.

## Reproduce

Use the project's pinned toolchain on Windows. The TLS worker needs the pinned Rust source component, Python with pip, and the Zig 0.14.1 compiler. The build script downloads the Windows wheel to .tools and checks its SHA-256 before extraction. The build compares the extracted compiler and libraries with the wheel before compiling native workers. The worker build uses upstream ring assembly from the Cargo registry because the default bare-metal target omits the ELF assembly list. Power off the dedicated VMs first. The three internet tests contact public services. The last one advances only the test VM's firmware clock for a negative test.

~~~powershell
.\dev.ps1 test
.\dev.ps1 lint
.\scripts\build-internet.ps1
python -I -B -S tests/uefi_image.py
python -I -B -S tests/capture_checks.py
python -I -B -S tests/internet.py --uefi
python -I -B -S tests/internet.py --google
python -I -B -S tests/internet.py --uefi --expired
.\scripts\virtualbox.ps1 -Internet -Uefi -PrepareOnly -Portable -VirtualSSD *>target/portable.log
.\tests\portable.ps1 -VirtualSSD
~~~

The optional cancellation test makes additional live requests. It uses its own build directory and dedicated VM. Run it after the standard tests.

~~~powershell
.\scripts\build-internet.ps1 -CancelLab
python -I -B -S tests/internet.py --uefi --cancel
~~~

The portable test reports paths to the paused clip and the HTTPS page for manual inspection. The native UEFI disk is target/internet/target/aether/aether-uefi.img and the BIOS disk is target/internet/target/aether/aether.img. Portable export creates a fresh machine and unregisters it without deleting its disk. Both the portable export and the source archive are unsigned development bundles.

## Local scripting in the native profile

Press Ctrl + L, enter `js 6*7` and press Enter to see 42. The 96-byte address bar includes the three-character prefix. Each submission gets a new user address space and a 256 KiB JavaScript heap. Results are limited to 192 printable ASCII bytes. Timing out, throwing or returning unsupported output stops that evaluation. Run `js while(true){}` followed by `js 123+333` to test recovery. Do not paste untrusted code or secrets.

The bundled [Micro QuickJS sources](https://github.com/bellard/mquickjs/tree/7dbcb772e3370951dda120de9ce38a749b5ca6eb) retain their upstream license in vendor/mquickjs. The worker uses the Zig distribution's musl x86-64 jump routines. Run `python -I -B -S scripts/verify-js.py` to check source and generated header hashes. Add `--bindings` after the Zig toolchain is available to compile a temporary generator and compare both headers. The restricted generator omits host bindings, timers, Date and Math.random. The manifest detects accidental changes and must itself come from a trusted checkout.

Local commands use their own execution mode. It receives source text and a result page. There is no DOM, network service, filesystem or persistent context exposed to it. The kernel tests functions, numeric operations, arrays, state disposal, missing host functions, syntax rejection, runaway execution and recovery at startup. This C runtime still needs independent review and fuzzing. The separate website execution mode is restricted as follows.

## Try a document update

In the native guest press Ctrl + L, type `dom 9` and press Enter. The guest changes one byte in its local HTML fixture before parsing it. The script reads that quantity and updates the output field. Gxsink displays the returned values as `9 x 7 = 63`. Use `dom` for the original quantity of six. This only accepts a single digit from 1 to 9. The local view has no HTTPS indicator and the command creates no network navigation.

## Website JavaScript and text nodes

Any HTTPS origin passing the normal address and certificate checks can supply a compatible document, including a confirmed link. Gxsink checks ordinary HTML responses for the supported nonce policy. A nonmatching response goes to the passive extractor. The legacy /aether-js.html path requires the active profile and rejects unsupported responses. Nothing here establishes that a publisher is safe. Use test data only.

Send HTTP/1.1 status 200 with a correctly framed length or chunked body and these two headers. Replace NONCE with a fresh unpredictable base64url value of 22 to 64 characters on each response. Both copies must match. The constants in the offline tests are fixtures only.

```http
Content-Type: text/html; charset=utf-8
Content-Security-Policy: default-src 'none'; script-src 'nonce-NONCE'
```

```html
<!doctype html>
<html><body>
<h1 id="label">Total</h1>
<p id="price">6</p>
<output id="answer">pending</output>
<script nonce="NONCE">
var price = document.getElementById('price');
document.querySelector('#answer').textContent = Number(price.textContent) * 7;
</script>
</body></html>
```

The native boot test requires this example to yield `Total 6 42`. It supplies the bundled HTTP response to the ordinary parser, a fresh JavaScript worker and the document checker. A separate test still exercises the legacy endpoint. These are synthetic responses. The public HTTPS regression uses text and metadata sites.

The grammar accepts lowercase tags in this order, optional whitespace between elements, up to 12 flat h1, h2, p, span, div or output elements and one trailing script. Each element needs a unique double-quoted ID of 1 to 32 ASCII letters, digits, underscores or hyphens. Element text is printable ASCII without markup, ampersands or vertical bars. Element records occupy at most 1024 bytes. Source is at most 1024 ASCII bytes, with tabs and line breaks allowed and the less-than character excluded.

The worker exposes a limited text model with body.children, document.getElementById and document.querySelector for a first tag match or ID. Assigning body.textContent replaces the displayed text. Otherwise the renderer joins child text values in order. The result must be 1 to 192 printable ASCII bytes without the link separator. JavaScript receives the data as a string separate from executable source. The site bindings reject eval and Function calls. There are no file, socket or navigation services for the script. The document API is experimental and lacks a full DOM, events, styles, external scripts and general CSP support.

## Native image without a network adapter

Run `python -I -B -S tests/standalone.py` after the internet build. This creates an aligned disk in target, validates it, and starts a 4 GiB QEMU guest without a NIC on each emulated controller. It checks EFI and kernel CRCs, both partition tables, the script checks and desktop readiness. Removing the PCnet device leaves networking offline. A present PCnet device must still pass the existing hardware checks. During the fixed startup script checks, each parser, document and JavaScript worker has a 20-tick limit to accommodate software CPU translation. Before the desktop starts, the scheduler restores the three-tick limit for all submitted scripts. The engine also retains its own interrupt budget. The default QEMU test uses instruction-counted virtual time to exclude CPU translation delays. Add --wall-clock to measure the host-sensitive variant. Add --portable after exporting the VirtualBox bundle to compare its VDI with the aligned image and cold boot the VDI in QEMU. The tests always use snapshot mode.

The storage allowlist covers the tested virtual controller IDs only. Do not flash this disk to physical storage.
