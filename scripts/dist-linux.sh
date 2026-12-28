#!/bin/zsh
# Linux x64 build in Docker, from a Mac or any other machine with Docker.
# The .deb, the AppImage and its .zsync end up in release/. Publish all three: update tools read the
# .zsync of the latest release to find the next AppImage, so all of them keep their names.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node -p 'require("./package.json").version')
work=target/dist-linux
rm -rf $work
mkdir -p $work/in $work/out release

npm run build:ui
COPYFILE_DISABLE=1 tar czf $work/in/source.tgz .gitignore Cargo.toml Cargo.lock LICENSE README.md build core mcp \
  src-tauri src scripts tests dist index.html package.json package-lock.json rustfmt.toml tsconfig.json vite.config.mjs

docker build --target pack -t bytescape-pack scripts/linux
docker build --target build -t bytescape-build scripts/linux
docker rm -f bytescape-build >/dev/null 2>&1 || true
docker run --name bytescape-build -v "$PWD/$work/in:/in:ro" -v "$PWD/scripts/linux:/scripts:ro" bytescape-build bash /scripts/build.sh
docker cp bytescape-build:/target/x86_64-unknown-linux-gnu/release/bytescape $work/out/bytescape
docker rm bytescape-build >/dev/null
docker run --rm --platform linux/amd64 -v "$PWD/$work/in:/in:ro" -v "$PWD/$work/out:/work" -v "$PWD/scripts/linux:/scripts:ro" \
  bytescape-pack bash /scripts/pack.sh "$version"

cp $work/out/Bytescape-$version.AppImage $work/out/Bytescape-$version.AppImage.zsync $work/out/Bytescape-$version-amd64.deb release/
ls -l release
