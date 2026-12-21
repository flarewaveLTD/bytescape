<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/analyze-dark.png">
    <img src="assets/screenshots/analyze-light.png" alt="Bytescape showing a 330 GB drive as a treemap: Movies, Library and Applications are the largest folders, with 46.2 GB suggested for cleanup" width="880">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2-arm64.dmg"><img src="assets/download-macos.svg" alt="Download for macOS (Apple Silicon, .dmg)" width="230"></a>
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2.exe"><img src="assets/download-windows.svg" alt="Download for Windows (x64, portable .exe)" width="230"></a>
  <a href="https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2.AppImage"><img src="assets/download-linux.svg" alt="Download for Linux (x64, AppImage)" width="230"></a>
</p>
<p align="center">
  <a href="https://github.com/flarewaveLTD/bytescape/releases/latest"><img src="assets/download-all.svg" alt="All downloads and versions" width="170"></a>
  <br><sub>v1.4.2 · signed and notarized for macOS, see the <a href="#download">install notes</a> for Windows and Linux</sub>
</p>

# Bytescape

See what is eating your disk. Bytescape scans a folder or a whole drive, draws it as a treemap, and lets you send the big stuff to Trash without leaving the app.

https://github.com/user-attachments/assets/82311ce5-e2ff-47da-8717-068220111ab0

## Features

- **Treemap and simple view.** Drill into any folder; sizes update live while the scan runs.
- **Fast scans, honest sizes.** Directory listing runs on worker threads; about two million files take a minute. Sizes are space on disk, and on macOS a scan of `/` counts firmlinked folders once.
- **Cleanup suggestions.** Old node_modules, git-ignored build output, tool caches (Xcode, Gradle, npm, Homebrew, pip), duplicates (confirmed byte for byte), old archives and logs are listed for you to review before anything moves to Trash. Move to Trash has a 6 second undo, and the treemap, folder sizes and totals update the moment you click.
- **Breakdown by file type.** Find every video, disk image or archive across the scan.
- **For agents.** A read-only MCP endpoint, off by default and reachable only from your computer, lets AI tools ask what is using your space.
- **Private.** Everything runs locally. Scanning is read-only, and nothing about your files leaves your machine. Saved scan data is deleted a day after the scan by default (or on quit, or after 3 or 7 days).

<table>
  <tr>
    <td width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/cleanup-dark.png">
        <img src="assets/screenshots/cleanup-light.png" alt="Cleanup screen: Xcode, Gradle, Homebrew and npm caches and old node_modules are selected; a duplicate video, old archives and logs are listed for review">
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

Download the current version (1.4.2) directly, or browse all versions on [Releases](https://github.com/flarewaveLTD/bytescape/releases):

| Platform | Download |
| --- | --- |
| macOS (Apple Silicon) | [Bytescape-1.4.2-arm64.dmg](https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2-arm64.dmg) or [.zip](https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2-arm64-mac.zip) |
| Windows (x64) | [Bytescape-1.4.2.exe](https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2.exe) (portable, no install) |
| Linux (x64) | [Bytescape-1.4.2.AppImage](https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/Bytescape-1.4.2.AppImage) or [bytescape-1.4.2.tar.gz](https://github.com/flarewaveLTD/bytescape/releases/download/v1.4.2/bytescape-1.4.2.tar.gz) |

The macOS build is signed with a Developer ID and notarized by Apple, so it opens like any other app. The Windows and Linux builds are not signed yet:

- **Windows** SmartScreen may warn: choose **More info**, then **Run anyway**.
- **Linux**: make the AppImage executable with `chmod +x Bytescape-*.AppImage`.

## Build from source

Requires Node.js 18 or newer.

```sh
npm install
npm run electron:dev   # run the desktop app
npm run dist:mac       # or dist:win, dist:linux
```

To use it in a browser instead, run `npm run build && npm start` and open `http://127.0.0.1:5178`.

## License

MIT
