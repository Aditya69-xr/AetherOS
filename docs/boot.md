# M0 and M1 status

Windows AMD64, PowerShell 7.7.0. Rustup proxies exist. The default Rustup directory returned access denied. A separate project-local probe found no nightly toolchain. The Rust download host failed DNS resolution. QEMU was absent from PATH and the standard Program Files directory. link.exe was absent from PATH. Check again in a regular host shell before installing anything.

Synthetic serial tests passed, including rejection of malformed resolutions, omitted markers and a failure after READY. Rust tests, host image builder, real guest boot and the desktop window have not been verified. No Rust build passed here. Replace these notes with current evidence when available.

## Setup retry

The user authorised installing all necessary build dependencies. Both MSVC and GNU Rustup download attempts failed to resolve static.rust-lang.org in this session. The WinGet launcher could not run, so no QEMU package was installed. The IDE command exited successfully but no acknowledgement file appeared. No compiler or QEMU boot was verified.

The project now has an automated setup and boot path. Run Build-Aether.cmd on Windows with network access. Seven log parser fixtures and three simulated installer flows passed. The tests do not represent Rust execution or hardware checks.
