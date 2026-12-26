# Aether 0.6.0 • 26 December 2026

[Launch instructions](../README.md) · [Native browser roadmap](Gxsink-plan.md)

## M5 boot and desktop

An isolated init task launches an embedded diagnostic exactly once. The diagnostic reads a byte from an immutable file, revokes access, verifies the old handle fails and sends the byte to init. The boot check also rejects a second launch and a read with the wrong right. Each task can have four handles. IPC holds one 32-bit value. Terminal provides `ls /system` and `cat /system/guide.txt` from two embedded files.

The boot test now handles page, protection, invalid instruction and device-unavailable faults. Integer-only user tasks trap on floating point use. Frames are reclaimed and the serial check requires `init=1 ipc=1`. General application loading, a full filesystem and unprivileged desktop apps remain open work. A bug in the desktop can still stop the guest.

Opaque foreground panes skip covered layers on eligible updates. At 1600×900 the QEMU median Enter-to-changed-frame time for 12 alternating ls/clear commands fell from 45.09 ms on 0.5 to 22.59 ms on 0.6. An independent 20-key run measured 21.58 ms median and 24.91 ms p95. Both include emulator control and framebuffer capture. Neither measures monitor latency, drag smoothness or sustained FPS.

## Reader trust boundary

Only Run-Reader enables this experimental path. The guest has no NIC or notes disk. COM2 connects to a trusted local launcher via pipes. It accepts sequenced requests and uses separate short-lived Windows Python workers for fetching and text extraction. A transport error stops further requests. Restart the Reader VM to recover. The helper trusts the guest to request only user-selected pages. It cannot independently verify a keystroke.

The fetch worker checks a pinned CA file, requires TLS 1.2 or newer and validates the hostname for DNS and the website. It requests one IPv4 answer set over encrypted DNS, rejects nonpublic addresses and connects directly to a numeric answer on port 443. No fallback to ordinary DNS, proxy settings or HTTP. No redirects, cookies, referrers, page subrequests, forms, automatic downloads or extensions. Only HTTP 200 HTML or plain text up to 512 KiB. URLs are limited to 96 ASCII characters with restricted syntax. Text is limited to 4,800 printable characters plus a title and six destinations. Reading order and links can be incomplete. Remote text can still mislead. Check destinations before pressing Enter.

Websites see the host address and requested path. The resolver sees domains. Network observers can infer destinations. Windows, endpoint software, swap and crash dumps can retain data. Closing Gxsink drops guest navigation state but cannot erase external records. The extractor's Python audit hook is defense in depth. Workers run with host user privileges and have no enforced OS confinement. Use only public, non-sensitive material. No native browser engine, site isolation for active content, anonymity, encrypted vault, signed updates or complete dependency audit. The standard persistent notes disk remains unencrypted.

Tested with Windows Python 3.14.8, OpenSSL 3.5.9 and certifi 2026.10.23. Review and rotate the pinned trust file with CA updates. Reference interfaces include [Python SSL](https://docs.python.org/3/library/ssl.html), [Cloudflare DNS JSON](https://developers.cloudflare.com/1.1.1.1/encryption/dns-over-https/make-api-requests/dns-json/) and [Google DNS JSON](https://developers.google.com/speed/public-dns/docs/doh/json).

## Evidence and scope

- Lint, 45 Rust tests, six setup simulations and six offline Python policy tests passed. Synthetic inputs cover response bounds, stale replies, malformed addresses, mixed DNS answers, trust bundle changes, redirects, attachments, duplicate frames and randomized extraction. Coverage-guided fuzzing and hostile campaign testing remain outstanding.
- QEMU smoke, input and two restarts passed at 900p with 1 GiB. Interaction and restart checks also passed at 720p with 256 MiB and 1080p with 2 GiB. Private restart dropped a synthetic note. A 60-second idle run passed. The offline guest packet capture contained zero packets.
- The Reader fixture followed a link and returned to the first page. Live guest tests loaded example.com and www.python.org via Cloudflare. The example title matched the reference pixels. No helper request was observed at startup, during typing, on link preview or upon reopening. Separate CPython audit-event tests observed only the encrypted resolver and example.com connections with each provider. These checks do not capture all host traffic. A system-wide host packet test, certificate failure matrix, sustained performance tests and independent security review are pending.
- Latency, idle, 720p and 1080p measurements preceded line-ending normalization of the two built-in text files. Core 900p interaction, privacy, traffic and Reader checks ran again after rebuilding.
- Image SHA-256 is `C864919B2E7276930887AA78058F5BF9496B47A7CBD34CC44E4E0ADD80C89CA5`. The archive excludes personal disks, toolchains and Python packages.

Run after setup and build from the project directory. The first two commands are offline. The last four make live requests.

```powershell
python -I -B -S tests/reader_policy.py
python -I -B -S tests/reader_vm.py
python -I -B -S tests/reader_vm.py --live
python -I -B -S tests/reader_vm.py --live --long
python -I -B -S tests/reader_connections.py cloudflare
python -I -B -S tests/reader_connections.py google
```
