# Aether OS 0.3.0 · Desktop preview

Double-click **Run-Aether.cmd** on Windows. The Aether splash gives way to a working desktop in QEMU. Click inside the guest to capture input. **Ctrl + Alt + G** releases it to Windows. Close the QEMU window when done. Open one instance per checkout.

## Try it

1. Type a line in Study. Press **Ctrl + S** and wait for **Saved to disk**. Click the Terminal window, type `help`, then press Enter.
2. Drag Notes by its title bar. Resize from the lower-right grip or click **Tile**. Use the square control to restore a tiled or maximised window.
3. Press **Alt + 3** for Focus. Write and save a second note. **Alt + F** opens Files, where selecting Study.txt takes you back to the first note.
4. Press **Alt + S**, choose Dusk and click **Save layout**. Reopen QEMU to resume. Settings itself closes on restart. Terminal starts fresh. **Reset layout** restores the defaults at the next boot and leaves saved notes alone.

| Action | Controls |
| --- | --- |
| Launcher | F1, the grid or right mouse button. Choose 1–4 or click. Esc dismisses. |
| Workspace | Alt + 1, 2, 3 for Study, Build, Focus |
| Open | Alt + N for Notes, T for Terminal, F for Files or S for Settings |
| Window | Tab to cycle, Alt + H to hide, Alt + X to maximise or restore, Alt + W to close, Alt + L to tile |
| Memory | Alt + M or click Memory. The clock measures guest uptime. |
| Edit | Arrows, Home, End, Delete, Backspace. Ctrl + A selects all. Ctrl + C, X and V use the guest clipboard. Ctrl + Z and Y undo and redo. |
| Notes | Ctrl + S saves this note. Ctrl + R restores the saved copy. Closing a note keeps its edits until the VM exits. |
| Terminal | `help`, `fetch`, `mem`, `uptime`, `echo hello`, `clear`, `notes`, `files`, `settings`, `study`, `build`, `focus`. Up recalls the last command. |
| Settings | 1–3 select wallpapers. Click pointer speed to switch between 1× and 2×. Ctrl + S saves the layout. |

## Your data

The launcher keeps a 1 MiB virtual disk in `data/notes.img` beside this README. Back up that file with QEMU closed. Rebuilds leave it in place. Save each workspace's note separately. **Unsaved changes are lost when QEMU closes.** If the status says RAM only or Saved in RAM, that session has no persistent storage. Keep the original disk if a volume error occurs.

There are three notes of up to 8,192 ASCII characters each. The input layout is US English. Files lists only those notes. The disk is unencrypted and may contain previous versions. Keep sensitive data out of the preview. The terminal supports the built-ins above. The current apps share kernel privilege. An app bug can stop the entire guest.

## Build and verify

Use a writable directory on 64-bit Windows with PowerShell 5.1 or later, curl and 7-Zip. An existing QEMU installation can substitute for the extractor. A fresh checkout downloads missing tools and packages and needs several GB for the build cache. **Build-Aether.cmd** runs setup, tests and two cold boots, then opens the desktop. **Run-Aether.cmd** reuses an existing build or starts setup if needed.

```powershell
.\dev.ps1 doctor
.\setup.ps1 -Headless
.\dev.ps1 lint
.\dev.ps1 interact
.\dev.ps1 soak -DurationSeconds 120
.\dev.ps1 launch
```

Use `.\dev.ps1 run` after edits to rebuild and open the desktop. The scripts configure Rust and QEMU locally under `.tools` and restore the invoking environment. Bare rustup or cargo may use a different toolchain home. Close QEMU before rebuilding.

The x86-64 Rust kernel boots in a BIOS virtual machine with one emulated CPU, 256 MiB RAM and no network, host shares or attached physical drives. Only use the image in QEMU. The original HTML file is an early design reference. The live interface is drawn in Rust inside the guest.

See [verification](docs/testing.md), [boot records](docs/boot.md), [architecture and milestones](docs/architecture.md) and [licences](docs/licenses.md).
