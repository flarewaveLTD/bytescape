# Mac App Store listing

Everything App Store Connect asks for, ready to paste. Limits are App Store
Connect's; counts are in brackets.

## App information

- **Name** (30): Bytescape [9]
- **Subtitle** (30): See what fills your disk [24]
- **Bundle ID**: io.flarewave.bytescape (new for the App Store build; the direct-download app keeps io.github.arshtepe.bytescape so existing installs keep their settings)
- **SKU**: bytescape-mac
- **Primary category**: Utilities
- **Secondary category**: Developer Tools
- **Content rights**: does not contain, show or access third-party content
- **Age rating**: 4+ (no objectionable content)
- **Copyright**: 2026 Flarewave AI Limited
- **Price**: Free, all territories

## URLs

- **Support URL**: https://bytescape.flarewave.io/
- **Marketing URL**: https://bytescape.flarewave.io/
- **Privacy Policy URL**: https://bytescape.flarewave.io/privacy.html
- **License agreement**: keep Apple's Standard EULA (it already disclaims warranties, "AS IS", and limits liability). Our own terms are at https://bytescape.flarewave.io/terms.html for the direct downloads.
- **Support contact** (App Review guideline 1.5): the Support URL page links support@flarewave.io and GitHub issues.

## Promotional text (170)

See your disk as a map of what takes the space. Find the biggest folders, old
caches and leftover build output, and move them to Trash in a click. [146]

## Description (4000)

Bytescape scans a folder or a whole drive and shows it as a map where every
block is sized by the space it uses. The biggest things stand out at once, so
you can see where your storage went and decide what to remove.

Map and list
Click any block to look inside that folder. The panel beside the map shows the
selected folder's size, item count and its largest contents. Prefer a list?
Simple mode shows the biggest folders first, with buttons to open them, show
them in Finder or copy their full path.

Cleanup suggestions
Bytescape points out old node_modules folders, git-ignored build output and the
caches of Xcode, Gradle, npm, Homebrew and pip. Duplicate files, old archives
and logs are listed too. You review every suggestion before anything moves to
Trash, and Move to Trash has a 6 second undo. The map and totals update the
moment you click.

Every file of a kind
Break a scan down by file type to find every video, disk image or archive,
wherever it is.

Fast scans, real sizes
About two million files take a minute. Sizes are space on disk, the way Finder
counts it, so sparse disk images and compressed files show what they really
cost.

For AI tools
Turn on the read-only MCP endpoint and your coding agent can ask what is using
your space. It is off by default and only answers on your Mac.

Private
Everything runs on your Mac. Scanning only reads, nothing about your files
leaves your computer, and saved scan data is deleted a day after the scan, or
sooner if you choose.

Free and open source under the MIT license.

## Keywords (100)

disk,space,storage,analyzer,treemap,cleanup,usage,cache,duplicates,files,folders,node_modules [93]

## What's New (first App Store version)

First release on the Mac App Store.

## App Privacy

- **Data collection**: Data Not Collected. The app has no analytics, no
  accounts and no network calls to us; its only server listens on 127.0.0.1
  for its own window and its read-only MCP endpoint (off by default, local
  only). Crash reports stay on the Mac.

## Review notes

Bytescape is a disk space analyzer. To test: open the app, choose Scan a
folder, pick any folder (for example Downloads) in the panel that opens, and
the map appears within seconds. Cleanup shows suggestions for that folder;
nothing is moved to Trash without a click, and every move can be undone for 6
seconds. No account or sign-in is needed.

## Screenshots

2880 x 1800 (16:10), in `store/screenshots/`, in this order:

1. `1-analyze-dark.png`: the map of a drive with the folder panel
2. `2-simple-light.png`: Simple mode, biggest folders first
3. `3-cleanup-dark.png`: cleanup suggestions
4. `4-types-light.png`: breakdown by file type
