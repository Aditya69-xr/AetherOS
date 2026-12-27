# Gxsink native TCP lab

## Try the build

Use Windows with VirtualBox 7 and Python 3.11 or later. Allow 4096 MiB for the desktop, another 256 MiB for the server and extra memory for the host. The download contains all three BIOS images. Extract the whole ZIP to a writable folder.

1. Open Run-VirtualBox-Native-Lab.cmd. Keep its console open. It creates a new private switch and two disposable guests.
2. In Gxsink press Ctrl+L, type **lab** and press Enter. The address bar should show **aether://lab**. Repeat to fetch again. Ctrl+I shows how the page arrived.
3. Try **example.com** in this profile. The browser should block it before sending a request.
4. Right Ctrl releases input. Power off the desktop when finished. The launcher removes both temporary machines. The lab records serial status and synthetic packets under target/native-reader.

Use Run-VirtualBox-Reader.cmd separately for public HTTPS text through Windows. The normal desktop and the Windows-assisted Reader do not include the PCnet driver. Run-VirtualBox-Workspace.cmd creates a new unencrypted disk for the new desktop. Previous files stay in earlier VirtualBox Workspace machines, including Aether Workspace - 6398B81358.

## What runs where

| Component | Job | Limit |
| --- | --- | --- |
| Aether kernel | Memory allocation, page tables, timer, keyboard, mouse, disk and framebuffer | The desktop still runs with kernel privileges |
| Address checker | Validates the typed lab address in user mode | The browser must also approve the exact address and profile |
| Native desktop | Uses a dedicated PCnet adapter, one socket and the guest timer | Only the fixed lab request is transmitted |
| Second Aether VM | Listens on 10.0.2.2 port 8043 and returns one text document | Synthetic data, no authentication or TLS |
| Windows launcher | Creates the guests and captures their test traffic | Windows controls the hypervisor and can inspect its guests |
| Windows HTTPS helper | Resolves public names, checks certificates and extracts text for the separate Reader | No native public HTTPS, scripts or video |

## Implementation

The native-reader Cargo feature builds into target/native-build. The regular release image is separate. The driver reserves a page-aligned DMA region below 4 GiB before the general allocator sees the boot memory map. The desktop uses a bounded request buffer and a fresh local port per connection. It processes at most one incoming frame per desktop pass. A request expires after 1200 timer ticks. This bounds normal work but does not isolate the driver from the kernel.

Only the fixed lab URL can open a connection. The server never receives arbitrary text from the address bar. The receiver requires a clean close, an exact length and printable text within size limits. It rejects extra fields, embedded controls and mixed protocols. The profile never claims HTTPS verification. The PCnet test has a synthetic server clock and predictable connection state. Keep both guests on the internal switch.

## Verification

Run from the repository after setup.

```powershell
.\tests\native-reader.ps1
.\tests\virtualbox-network.ps1
.\dev.ps1 lint
.\dev.ps1 test
.\dev.ps1 interact
.\dev.ps1 traffic
.\dev.ps1 privacy
python -I -B -S tests/reader_policy.py
```

The native browser test drives keyboard input in a 1280 by 720 guest. It tries a public address first, then loads the local document twice. Captures from both endpoints must agree on frame contents in each direction. The verifier checks both complete streams, endpoints, checksums, the exact expected document and negative controls for missing and extra frames. The test run recorded 14 frames at each endpoint. Frame counts can change with timing.

The interactive launcher uses the same images with a visible desktop and a limited CPU allocation for the test server. The automated checks use headless guests. No claim of a measured improvement in drag latency is made.

## Remaining backend work

The network service still needs process isolation, production clocks and entropy, secure DNS, trusted certificate validation and a maintained native TLS implementation. General browsing also needs a maintained engine, process isolation per site and permission controls. YouTube playback needs media decoding and audio output. Workspace encryption, protected update state and a recovery installer are unfinished. See [the previous M9 notes](m9-backend.md) for the separate host-side update experiment.

## Image SHA-256

| Image | Digest |
| --- | --- |
| Ordinary desktop | B691BE63DD2CEF4F2B8CBBB51C9DAF59CCED5D9AB3389A53497067C20FEC43E8 |
| Native lab desktop | 49E3C7E1BC12A80297D4305985A4D043C0F8AB5F2F923089B453C452799EC24E |
| Native lab server | F2F4C831D674F215D41757825C908420D892CBD81CC868744E14CAEEB49BBBE7 |

These hashes identify the tested binaries. The development ZIP is unsigned.
