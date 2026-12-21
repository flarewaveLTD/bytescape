# Product Hunt launch

Draft for the Bytescape launch. Limits are Product Hunt's; counts in brackets.

## Basics

- **Name**: Bytescape
- **Tagline** (60): See what is eating your disk, then clean it up [46]
- **Links**: https://bytescape.flarewave.io and https://github.com/flarewaveLTD/bytescape
- **Pricing**: Free
- **Open source**: yes, MIT
- **Topics**: Mac, Developer Tools, Open Source, Productivity
- **Makers**: the Flarewave account (and anyone else on the team)

## Description (260)

Bytescape scans a folder or a whole drive and shows it as a map of what takes the space. Find the biggest folders, old caches and build output, and move them to Trash with undo. Free and open source, runs locally on macOS, Windows and Linux. [241]

## Media

- **Thumbnail** (240 x 240): `product-hunt/thumbnail.png`
- **Gallery** (1270 x 760), in this order:
  1. `product-hunt/gallery-1-analyze-dark.png`: the map of a drive
  2. `product-hunt/gallery-2-simple-light.png`: Simple mode
  3. `product-hunt/gallery-3-cleanup-dark.png`: cleanup suggestions
  4. `product-hunt/gallery-4-types-light.png`: every file type
- **Video**: Product Hunt takes a YouTube link, not an mp4 upload. The 28 second
  tour is `docs/video/bytescape-tour.mp4`; upload it to YouTube (unlisted is
  fine) and paste the link, or launch without a video.

## First comment (maker)

Hi Product Hunt! I built Bytescape because my Mac kept running out of space
and I could never tell where it went.

Bytescape scans a folder or a whole drive and draws it as a map: every block
is a folder or file, sized by the space it really takes on disk. Click into
anything to see what is inside. If you prefer a list, Simple mode shows the
biggest folders first.

For developers it also points out the usual suspects: old node_modules,
git-ignored build output and the caches of Xcode, Gradle, npm, Homebrew and
pip. You review everything before it goes to Trash, and every move can be
undone for a few seconds.

A few things I cared about:
- Everything runs on your computer. No account, no analytics, nothing leaves
  your machine.
- Sizes are space on disk, the way Finder counts it.
- About two million files take a minute.
- There is an optional read-only MCP endpoint, off by default, so your coding
  agent can ask what is using your space.

It is free and open source (MIT). The Mac build is signed and notarized by
Apple; Windows and Linux builds are on GitHub too. I would love to hear what
you would want it to find next.

## Launch day

- Product Hunt days run from 00:01 Pacific. Launching early in the day gives
  the most hours on the front page; Tuesday to Thursday are the busiest.
- Have the GitHub release and the site live first, so the links show 1.4.1.
- Share the launch link from the Flarewave X account once it is live.
