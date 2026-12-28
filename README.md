<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/analyze-dark.png">
    <img src="assets/screenshots/analyze-light.png" alt="Bytescape showing a 412 GB home folder as a treemap: Movies, Library and Projects are the largest folders, with 62.5 GB suggested for cleanup" width="880">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3-arm64.dmg"><img src="assets/download-macos.svg" alt="Download for macOS (Apple Silicon, .dmg)" width="230"></a>
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3.exe"><img src="assets/download-windows.svg" alt="Download for Windows (x64, portable .exe)" width="230"></a>
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3.AppImage"><img src="assets/download-linux.svg" alt="Download for Linux (x64, AppImage)" width="230"></a>
</p>
<p align="center">
  <a href="https://github.com/flarewaveLTD/bytescape/releases/latest"><img src="assets/download-all.svg" alt="All downloads and versions" width="170"></a>
  <br><sub>v2.0.3 · signed and notarized for macOS, see the <a href="#download">install notes</a> for Windows and Linux</sub>
</p>

# Bytescape

See what is eating your disk. Bytescape scans a folder or a whole drive, draws it as a treemap, and lets you send the big stuff to Trash without leaving the app.

[Watch the one minute tour](https://bytescape.flarewave.io/video/bytescape-2.0.mp4)

## Features

- **Treemap and simple view.** Drill into any folder; sizes update live while the scan runs.
- **Fast scans, honest sizes.** Folders are read on several threads; about two million files take a minute. Sizes are space on disk, and on macOS a scan of `/` counts firmlinked folders once.
- **Cleanup suggestions.** Old node_modules, git-ignored build output, tool caches (Xcode, Gradle, npm, Yarn, Homebrew, CocoaPods, pip and more), old archives and logs. Only what can be made again and was not used for a month is ticked. Sizes count the space you really get back: files that share their space, as package managers and macOS copies do, are not promised twice. Move to Trash has a 6 second undo.
- **Duplicates.** Files with exactly the same contents, whatever they are called, compared byte for byte. You choose which one stays, and one always does. Files in git projects, apps and photo libraries are left alone. On Windows other built-in disks count too, but there only photos, videos, music, documents and archives, and never in folders of programs, games or projects.
- **Breakdown by file type.** Find every video, disk image or archive across the scan.
- **Ask AI.** Copy one message into Claude Code, Codex or Cursor, and it looks at your scan and tells you what is safe to delete. If you allow it, it can also move files to Trash for you: Bytescape shows you the list and asks, every time. Off by default. It sees names, sizes and dates, never what is inside your files. Each message carries a random key that works only on your computer and only until you close Bytescape.
- **Nothing missed on a Mac.** macOS hides some folders from apps, like iPhone backups, Mail and Messages. Bytescape names the ones it could not read and shows how to allow access.
- **Private.** Everything runs locally. Scanning is read-only, and nothing about your files leaves your machine, unless you let an AI app of yours read a scan. Scan data is deleted when you close the app, unless you choose to keep it for 1, 3 or 7 days.

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/cleanup-dark.png">
        <img src="assets/screenshots/cleanup-light.png" alt="Cleanup screen: build output, node_modules and tool caches that can be made again are selected; an old backup is left for you to decide">
      </picture>
    </td>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/simple-dark.png">
        <img src="assets/screenshots/simple-light.png" alt="Simple mode: the biggest folders as a list, with Open and Copy path buttons">
      </picture>
    </td>
  </tr>
  <tr>
    <td align="center"><sub>Cleanup: suggestions to review before moving to Trash</sub></td>
    <td align="center"><sub>Simple mode: biggest folders first, open or copy any path</sub></td>
  </tr>
</table>

## Download

Download the current version (2.0.3) directly, or browse all versions on [Releases](https://github.com/flarewaveLTD/bytescape/releases):

| Platform | Download |
| --- | --- |
| macOS (Apple Silicon) | [Bytescape-2.0.3-arm64.dmg](https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3-arm64.dmg) or [.zip](https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3-arm64-mac.zip) |
| Windows (x64) | [Bytescape-2.0.3.exe](https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3.exe) (portable, no install) |
| Linux (x64) | [Bytescape-2.0.3.AppImage](https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3.AppImage) or [.deb](https://github.com/flarewaveLTD/bytescape/releases/download/v2.0.3/Bytescape-2.0.3-amd64.deb) |

The macOS build is signed with a Developer ID and notarized by Apple, so it opens like any other app. The Windows and Linux builds are not signed yet:

- **Windows** SmartScreen may warn: choose **More info**, then **Run anyway**. The app uses Microsoft WebView2, which is part of Windows 11 and of Windows 10 with its updates.
- **Linux**: make the AppImage executable with `chmod +x Bytescape-*.AppImage`, or install the `.deb` with `sudo apt install ./Bytescape-*.deb`. Both need Ubuntu 22.04, Debian 12 or newer. AppImageUpdate and AppManager can update the AppImage from 2.0.3 on.

## Build from source

Bytescape is written in Rust with [Tauri](https://tauri.app); the window is React and TypeScript. You need [Rust](https://rustup.rs), Node.js 22 or newer, and Tauri's [system packages](https://tauri.app/start/prerequisites/).

```sh
npm install
npm run dev      # run the app, reloading as you edit
npm run build    # make the app and its installer for this system
npm test         # all tests: Rust and the window
npm run lint
```

`scripts/dist-linux.sh` makes the Linux files in Docker, on a Mac too: the `.deb`, the AppImage and its `.zsync`, which AppImage managers use to update the app.

| Folder | What is in it |
| --- | --- |
| `core` | Scanning, saved scans, cleanup rules, Trash. No UI. |
| `mcp` | The tools for AI apps: they read scans, and can ask you to move files to Trash. |
| `src-tauri` | The desktop app around them: window and tray icon. |
| `src` | What you see in the window. |

## License

MIT
