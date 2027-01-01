# AetherOS

**An experimental x86-64 operating system for developers, security researchers and people curious about how computers work.**

> **In development · 0.8.0 preview · M11 and M12 in progress**
>
> Try AetherOS in a disposable virtual machine. Keep passwords and sensitive files out of the preview. Physical installation and everyday use are still ahead.

[Try it](#try-aetheros) · [Desktop guide](docs/launcher-guide.md) · [Test results](docs/m11-m12-review.md) · [Roadmap](docs/roadmap.md)

![AetherOS desktop with Gxsink displaying the result of a JavaScript calculation in an isolated process](docs/gxsink-desktop.png)

*The native desktop running in VirtualBox. Gxsink has just used JavaScript to change the text of a local HTML page.*

## Why build another operating system?

AetherOS explores a practical question. Can a developer have a familiar desktop, a useful terminal and a private workspace on a machine with limited memory, while keeping the different parts of the system isolated?

The project targets a **4 GiB guest**. It combines graphical workspaces with command-line tools and gives you a way to start a fresh session in memory. The long-term goal is to boot from an SSD and run independently on a PC. Today, a virtual machine gives us a repeatable place to build drivers, test crashes and check what leaves the guest over the network.

AetherOS has its own kernel. When you type in Terminal or move a window, Aether handles the input and draws the result. Windows currently provides the build environment, and VirtualBox or QEMU supplies the virtual hardware.

## What works today

| Area | What you can try | Current limits |
| --- | --- | --- |
| Desktop | Use the keyboard and mouse, tile windows and switch between Study, Build and Focus. | Features vary by launch profile. |
| Terminal and apps | Explore built-in commands, edit Notes, browse files and use Calculator. | Terminal runs a limited set of commands. Existing Linux and Windows applications cannot run directly. |
| Gxsink | Open small public HTTPS pages, inspect connections and run local JavaScript. | The browser displays text. Only a narrow set of pages can run a single approved inline script. |
| Media | Play, pause and replay a bundled silent VP8 video. Request a YouTube title and channel. | YouTube streaming and synchronized audio and video are unfinished. |
| Storage | Boot virtual disks and test reads through emulated SATA and NVMe controllers. | Physical SSD boot, installation and recovery remain unverified. |

## How it works

Follow a request for `example.org` through the **native internet** preview.

1. **The desktop** passes the address to Gxsink. The Rust kernel manages memory and runs the browser, Terminal and Notes in separate user processes.
2. **Networking** runs inside Aether. A PCnet driver talks to the virtual network card. The guest uses TCP, DNS over HTTPS and TLS 1.3 with `rustls`, `ring` and `webpki-roots`. VirtualBox provides network access through NAT. No Windows browser helper handles the request in this profile.
3. **The browser** parses the response and displays supported text and links. On compatible pages, a matching Content Security Policy nonce can authorize one short script. A separate Micro QuickJS worker can read and update a limited set of text elements.
4. **The display** is drawn in Rust inside the guest. The kernel and desktop source are in [kernel](kernel) and [crates/desktop](crates/desktop). The [parser](crates/gx-parser), [JavaScript worker](crates/gx-js) and [TLS worker](crates/gx-tls) are available to inspect separately.

The **offline desktop** and **legacy Windows-assisted Reader** are separate configurations. The offline desktop shares more kernel privileges. The legacy Reader sends browser requests through a Windows helper. See the [launcher comparison](docs/launcher-guide.md) before choosing a profile.

## Privacy and security boundaries

The native preview keeps the workspace in RAM. Press **Ctrl + Shift + X**, then **Enter**, to discard the session and restart the desktop. Power off the VM when finished. Saving its state can preserve guest memory on the host.

A session reset cannot erase records held by a website, DNS resolver or host. Sites can see your public IP address. Optional persistent workspace disks are unencrypted. Process isolation is incomplete, and a fault can still stop the guest.

Tests check for unexpected network connections, rejected certificates, runaway scripts and memory returned by workers. The [regression report](docs/m11-m12-review.md) describes which builds and scenarios were tested. TLS remains experimental.

## Why development takes time

A small feature on the desktop can depend on several layers below it. Playing the local video, for example, proves that the guest can decode and display frames. Streaming a website's video also requires a compatible browser, a player that can fetch and buffer media, audio output and a shared clock to keep sound and pictures together.

| Active milestone | Work still needed |
| --- | --- |
| **M11 — Native browser and isolation** | Integrate a maintained browser engine, support general website JavaScript, isolate sites and stream media. Harden certificate handling, trusted time, randomness and root updates, then review those protections independently. |
| **M12 — Independent boot** | Validate firmware and storage drivers on physical hardware, protect existing disk contents and test recovery after interrupted installations and updates. |

A virtual disk can be restored in seconds. A storage bug on a real SSD can destroy someone's files. That is why the project tests malformed disks and interrupted writes in disposable environments before attempting physical installation.

**M13 is on hold** while M11 and M12 remain open. Progress is tracked through working builds and repeatable tests. There is no fixed completion date.

## Try AetherOS

For a source build, use a writable folder on 64-bit Windows with Git, PowerShell 5.1 or newer, curl, 7-Zip, Python with pip and Oracle VirtualBox 7. Allow several GB for local tools and build files, plus 4 GiB of guest RAM and memory for Windows. The native profile needs a virtual CPU exposing RDRAND.

```powershell
git clone https://github.com/Aditya69-xr/AetherOS.git
cd AetherOS
.\setup.ps1 -Headless
.\scripts\build-internet.ps1
.\Run-Aether-Independent.cmd
```

Setup downloads tools and dependencies, runs tests and checks that the offline build boots. See [native build and verification](docs/native-internet.md) for prerequisites and diagnostics. For the offline QEMU desktop, follow the [desktop guide](docs/launcher-guide.md#build-and-verify).

Once the desktop opens, press **Alt + G** for Gxsink.

- Press **Ctrl + L**, type `dom 9` and press **Enter** to reproduce the screenshot without a network request. Try another digit from 1 to 9.
- Enter `example.org` to request a public page. Press **Ctrl + I** to inspect the connection.
- Press **Ctrl + M** to play the local video. **Space** pauses or resumes playback and **Esc** returns to the page.
- Press **Alt + T** and type `help` to explore Terminal.

## Explore the project

- [Architecture](docs/architecture.md) and [boot process](docs/boot.md)
- [Storage and audio experiments](docs/device-lab.md)
- [Testing guide](docs/testing.md) and [milestone roadmap](docs/roadmap.md)
- [Third-party licences](docs/licenses.md)

If you encounter a bug, include the commit, launch profile, VM version and steps to reproduce it. Remove private details from screenshots and logs before sharing them.
