# AetherOS desktop and launcher guide

[Project overview](../README.md) · [Native browser setup](native-internet.md)

## Choosing a launch profile

**Native internet preview** · Open **Run-Aether-Independent.cmd** for the UEFI build or **Run-VirtualBox-Native-Internet.cmd** for BIOS. Both use the guest PCnet driver, TCP, DNS over HTTPS and TLS 1.3. Gxsink, Terminal, Notes, Calculator logic, TCP and TLS run in separate user processes. Use Alt + G, Alt + T and Alt + N to switch between private views. Close the browser with Alt + W and open Calculator with Alt + C. Press Ctrl + I in Gxsink for network diagnostics. Alt + P opens privacy controls. Ctrl + Shift + X followed by Enter discards the entire RAM session and starts a fresh desktop. The M12 export reads the EFI loader and kernel through its virtual SATA driver. The terminal runs wc, head and tail text analysis in a separate process. Press **Ctrl + M** in Gxsink to play the local silent VP8 demo. Space pauses or replays it, and Esc returns to browsing. The [offline device lab](device-lab.md) also exercises NVMe and stereo PCM output. Neither requires a host browsing helper. The separate portable VM opens directly in VirtualBox. Try Ctrl + L then **example.org**. Read [native setup, verification and limitations](native-internet.md) before use. This is a text reader with an experimental TLS provider. Keep sensitive information out of this preview.

See [M9 backend and M10 UEFI preview](m10-progress.md) for test results, isolation boundaries and the hardware checklist.

The [Gxsink native lab](native-reader.md) runs a 4 GiB desktop and a separate 256 MiB Aether server on a private VirtualBox network. Run **Run-VirtualBox-Native-Lab.cmd**, press Ctrl+L, type **lab**, then press Enter. This test transfers a fixed text page. The lab only handles private test traffic. The legacy Run-VirtualBox-Reader.cmd uses the Windows helper. Each new build gets an empty Workspace. Earlier Workspace VMs keep their files.

Choose one Windows launcher. RAM-only launchers discard notes and layout on power-off. Do not save VM state for private sessions. Public connections require one of the native internet or legacy Reader profiles.

| Launcher | Display | Guest memory | Storage |
| --- | --- | --- | --- |
| **Run-Aether-Independent.cmd** | 1280×800 | 4 GiB | EFI64 native HTTPS, RAM only |
| **Run-VirtualBox-Native-Internet.cmd** | 1280×720 | 4 GiB | BIOS native HTTPS, RAM only |
| **Run-VirtualBox.cmd** | 1280×720 | 4 GiB | Oracle VirtualBox, RAM only, offline |
| **Run-VirtualBox-UEFI.cmd** | 1280×800 tested | 4 GiB | EFI64, RAM only, offline |
| **Run-VirtualBox-Reader.cmd** | 1280×720 | 4 GiB | Gxsink text via Windows helper |
| **Run-VirtualBox-Workspace.cmd** | 1280×720 | 4 GiB | Separate unencrypted workspace disk |
| **Run-Reader.cmd** | 1600×900 | 4 GiB | RAM only, Windows HTTPS helper |
| **Run-Private.cmd** | 1600×900 | 4 GiB | RAM only, no serial file |
| **Run-Lite.cmd** | 1280×720 | 1 GiB | RAM only, no serial file |
| **Run-FullHD.cmd** | 1920×1080 fullscreen | 4 GiB | RAM only, no serial file |
| **Run-Aether.cmd** | 1600×900 | 4 GiB | Unencrypted notes disk and host boot log |

**VirtualBox** — Double-click Run-VirtualBox.cmd on Windows with Oracle VirtualBox 7 installed. The first run creates a VM for this build under virtual-machines/ using a copy of the supplied boot image. Release mouse and keyboard with Right Ctrl. Choose Power Off on exit. VirtualBox can save VM memory, logs and snapshots on Windows. This profile leaves your Aether data disk detached. A new image hash creates a separate VM. Do not move the registered machine's folder.

**Workspace** saves to a separate unencrypted virtual disk per image version. Switching builds can show an empty workspace. Earlier disks stay in their original VM folders.

**VirtualBox Reader** requires the dedicated Run-VirtualBox-Reader.cmd launcher each time. It reconnects the local Windows helper. Keep its console open. Use Right Ctrl to release input and Power Off to end a session. See the Python requirements below.

**QEMU** — Run-Private.cmd, Run-Lite.cmd, Run-FullHD.cmd, Run-Reader.cmd and Run-Aether.cmd use QEMU. Ctrl + Alt + F toggles fullscreen. For smaller screens run `.\dev.ps1 private -Display 720` after setup. Keep native scale for sharp text.

The Aether splash gives way to a working desktop in QEMU. Click inside the guest to capture input. **Ctrl + Alt + G** releases it to Windows. Close the QEMU window when done. Open one instance per checkout.

## Try it

- Click the local clock for the date. Uptime remains available in the terminal.
- Use **Alt + C**, the application launcher or the command `calc` for Calculator. Enter evaluates, Backspace corrects a digit, C clears and Esc closes. Arithmetic runs left to right and truncates to six decimal places.
- On **Run-Aether.cmd** or **Run-VirtualBox-Workspace.cmd**, try `echo hello > /home/demo`, `cat /home/demo`, `ls /home` and `rm /home/demo`. This is unencrypted disk storage with up to 16 files and 8 KiB total including names and metadata. Open Files with Alt + F. Switch between Notes, Home, Temp and System with the arrow keys or tabs. Choose a numbered entry to open it. Use PgUp and PgDown to scroll previews. See `cat /system/storage.txt` for the mount guide.


1. In a fresh Build workspace, click Terminal and try `ls`, `cat Build.txt` and `split`. Check a box in Build notes. Press **Alt + 1**, then **Alt + N** and type a line in Study. Press **Ctrl + S** and check whether the save is in RAM or on disk. Click the Terminal window, type `help`, then press Enter.
2. Drag Notes by its title bar. Resize from the lower-right grip or click **Tile**. Use the square control to restore a tiled or maximised window.
3. Press **Alt + 3** for Focus. Write and save a second note. **Alt + F** opens Files, where selecting Study.txt takes you back to the first note.
4. In the persistent launcher, press **Alt + S**, choose Dusk and click **Save layout**. Reopen QEMU to resume. Settings itself closes on restart. Terminal starts fresh. **Reset layout** restores the defaults at the next boot and leaves saved notes alone.

| Action | Controls |
| --- | --- |
| Launcher | F1, the grid or right mouse button. Choose 1–5 or click. Esc dismisses. |
| Workspace | Alt + 1, 2, 3 for Study, Build, Focus |
| Open | Alt + N for Notes, T for Terminal, F for Files or S for Settings |
| Window | Tab with an empty prompt to cycle, Alt + H to hide, Alt + X to maximise or restore, Alt + W to close, Alt + L to tile |
| Memory | Alt + M or click Memory. The clock measures guest uptime. |
| Edit | Arrows, Home, End, Delete, Backspace. Ctrl + A selects all. Ctrl + C, X and V use the guest clipboard. Ctrl + Z and Y undo and redo. |
| Notes | Ctrl + S saves this note. Ctrl + R restores the saved copy. Closing a note keeps its edits until the VM exits. |
| Terminal | `help`, `fetch`, `mem`, `uptime`, `echo hello`, `clear`, `notes`, `files`, `settings`, `study`, `build`, `focus`. Up and Down recall commands in the persistent launcher. Tab completes a partial command. |
| Settings | 1–3 select wallpapers. Click pointer speed to switch between 1× and 2×. Ctrl + S saves the layout. |

### Legacy Windows-assisted Gxsink Reader

Type python, rust, example or youtube in the address bar. A shortcut tile previews the destination. Press Enter to request it. Reader supports up to four temporary tabs. Ctrl + T creates one, Ctrl + Tab switches and Ctrl + W closes the current tab. Alt + W discards every tab. Alt + B and Alt + F move back and forward one web document.

For a YouTube title and channel preview press Ctrl + L, type **yt jNQXAC9IVRw** and press Enter. Use an exact 11-character video ID or a clean watch link without extra parameters. The Windows helper requests public metadata from YouTube. YouTube playback is unavailable inside Aether. For video, **YouTube-on-Windows.cmd** separately opens Microsoft Edge InPrivate on the host. Windows, Edge and the site handle that session under their own policies. The guest cannot start it.


Run **Run-Reader.cmd** for Cloudflare encrypted DNS or `Run-Reader.cmd google` for Google. Press **Ctrl + L**, type `example.com` and press Enter. Scroll with PgUp/PgDn. Click a link or press its number to preview the destination, then Enter to request it. Alt + B goes back one document. Ctrl + I shows connection details. Alt + W closes Gxsink and drops navigation state. Closing does not cancel a request already sent.

Only short public HTTPS addresses without query strings, credentials or ports work. Reader shows limited ASCII text and six links. Redirects, forms, downloads, images and website scripts are unsupported. The separate [native profile](native-internet.md) includes a local JavaScript command. Websites see the host IP. Use public documents only. See [scope and risks](release-06.md).

Run-Reader.cmd and the QEMU transport tests require local .tools QEMU from setup.ps1. The VirtualBox Reader uses Oracle VirtualBox instead. Both Readers require Windows Python 3.14 and the certifi 2026.10.23 CA file in that interpreter's purelib. The helper checks the file digest and fails closed on a mismatch. For a fresh install, use a dedicated Python environment with that package. Never bypass verification. Offline launchers need no Python.

In Terminal try `ls /system` and `cat /system/guide.txt`.

### Gxsink in offline launchers

Click **Gxsink**, press **Alt + G**, enter `gxsink` in Terminal or choose 5 from the launcher. Press Ctrl + L, type `aether://kernel` and press Enter. Use the sidebar, keys 1–5, Backspace or Alt + B (back), Alt + F (forward), Home and Ctrl + I (local page details). Alt + W closes the window and discards its in-memory navigation list. External URLs are blocked. The five bundled guides are text documents. Web browsing, HTML, scripts, downloads and online developer tools are unavailable.

### Scratch files

Try this sequence in Terminal. Both Linux and Windows command names work for listing, reading and removing temporary files.

```text
uname -a
ls /
echo hello > /tmp/demo
echo Aether >> /tmp/demo
dir /tmp
type /tmp/demo
wc /tmp/demo
rm /tmp/demo
```

All workspaces share a single temporary directory. Use absolute paths under `/tmp`. At most 16 files of 4096 bytes each fit. Names allow ASCII letters, digits, dots, underscores and hyphens, up to 48 characters with no leading dot. Only the Notes editor saves notes. Scratch files are lost on exit in every launcher.

### Terminal and privacy

- Ctrl + Shift + T creates a tab, Ctrl + 1–4 selects a tab, Ctrl + Shift + D splits or switches panes and Ctrl + Shift + W closes a pane or tab. A short window can show only the selected pane.
- Ctrl + Shift + P opens the command list. Try `pwd`, `wc Build.txt`, `newtab` and `privacy`. The shell runs built-ins over notes and temporary files. External programs, Git and web browsing are unavailable.
- Ctrl + R searches session history in the persistent launcher. Ctrl + A and E jump to either end, Ctrl + W deletes a word, Ctrl + C cancels input. Ctrl + Shift + C copies the input and Ctrl + Shift + V inserts one printable ASCII line from the guest clipboard.
- Ctrl + L clears the display. Use `forget` or Ctrl + Shift + K in Terminal to clear the workspace's terminal sessions and shared clipboard. Use **Alt + P** then **Ctrl + Shift + K** for all workspaces. Esc closes the privacy panel.
- RAM-only mode skips command recall and keeps only the latest command output per pane. **Alt + P**, then **Ctrl + Shift + X**, then **Enter** discards the private workspace contents including notes, undo history, temporary files, terminal panes and clipboard. Press Esc instead of Enter to cancel. This command is unavailable with a notes disk attached.
- Clearing terminals alone leaves notes, scratch files and saved data intact. It does not guarantee erasure from memory, swap, snapshots, crash reports or host logs. The host remains trusted.

## Your data

Run-Aether.cmd keeps a 1 MiB virtual disk in `data/notes.img` in the project root. Back up that file with QEMU closed. Rebuilds leave it in place. Save each workspace's note separately. **Unsaved changes are lost when QEMU closes.** If the status says RAM only or Saved in RAM, that session has no persistent storage. Keep the original disk if a volume error occurs.

There are three notes of up to 8,192 ASCII characters each. The input layout is US English. Files previews text documents and opens workspace notes. The disk is unencrypted and may contain previous versions. Keep sensitive data out of the preview. The terminal supports the built-ins above. The offline desktop and apps still share kernel privilege. The native internet profile separates the browser, Terminal and Notes. Files shares the Notes process. Gxsink address checks, document validation and boot test tasks run in separate address spaces. An app bug can stop the entire guest.

## Build and verify

Use a writable directory on 64-bit Windows with PowerShell 5.1 or later, curl and 7-Zip. An existing QEMU installation can substitute for the extractor. A fresh checkout downloads missing tools and packages and needs several GB for the build cache. **Build-Aether.cmd** runs setup, tests and two cold boots, then opens the desktop. **Run-Aether.cmd** reuses an existing build or starts setup if needed.

```powershell
.\dev.ps1 doctor
.\setup.ps1 -Headless
.\dev.ps1 lint
.\dev.ps1 interact
.\dev.ps1 privacy
.\dev.ps1 traffic
.\dev.ps1 latency
.\dev.ps1 soak -DurationSeconds 120
.\dev.ps1 launch
```

Use `.\dev.ps1 run` after edits to rebuild and open the desktop. The scripts configure Rust and QEMU locally under `.tools` and restore the invoking environment. Bare rustup or cargo may use a different toolchain home. Close QEMU before rebuilding.

The default offline QEMU profile boots the x86-64 Rust kernel in a BIOS virtual machine with one emulated CPU, 4 GiB RAM by default and no network, host shares or attached physical drives. Only use the image with the supplied VM profiles. The original HTML file is an early design reference. The live interface is drawn in Rust inside the guest.

See [0.8 changes and limits](release-08.md), [verification](testing.md), [boot records](boot.md), [architecture and milestones](architecture.md) and [licences](licenses.md).
