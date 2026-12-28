#!/bin/bash
# In the `pack` image: make the .deb, the AppImage and its .zsync from /work/bytescape and /in/source.tgz.
# The files end up in /work under their release names.
set -euo pipefail
version=$1
name="Bytescape-$version.AppImage"
# Where update tools look for the next version. The name must match the release file, see dist-linux.sh.
update_info="gh-releases-zsync|flarewaveLTD|bytescape|latest|Bytescape-*.AppImage.zsync"

mkdir -p /src /target/release
tar --warning=no-unknown-keyword -xzf /in/source.tgz -C /src
cp /work/bytescape /target/release/bytescape
export CARGO_TARGET_DIR=/target NO_STRIP=1
cd /src
# AppImage tools cannot start themselves under emulation, so on a Mac this stops after filling the
# AppDir and fetching the tools. The steps below finish the job the same way on every machine.
cargo-tauri bundle --bundles deb,appimage --verbose || echo "Tauri stopped at the AppImage: finishing it here"
cp "/target/release/bundle/deb/Bytescape_${version}_amd64.deb" "/work/Bytescape-$version-amd64.deb"

bundle=/target/release/bundle/appimage
tools=/tmp/tools
mkdir -p $tools/path
for tool in linuxdeploy-07333c6-x86_64 linuxdeploy-plugin-appimage; do
  # An AppImage is a program followed by a packed folder: the folder starts where the program ends.
  offset=$(python3 -c '
import struct, sys
b = open(sys.argv[1], "rb").read(64)
print(struct.unpack_from("<Q", b, 40)[0] + struct.unpack_from("<H", b, 58)[0] * struct.unpack_from("<H", b, 60)[0])
' "$bundle/tools/$tool.AppImage")
  unsquashfs -q -n -o "$offset" -d "$tools/$tool" "$bundle/tools/$tool.AppImage" >/dev/null
done
cp $bundle/tools/linuxdeploy-plugin-gtk.sh $tools/path/
printf '#!/bin/sh\nexec %s/linuxdeploy-plugin-appimage/AppRun "$@"\n' $tools > $tools/path/linuxdeploy-plugin-appimage
chmod +x $tools/path/*

export PATH=$tools/path:$PATH ARCH=x86_64
export OUTPUT="/work/$name" LDAI_OUTPUT="/work/$name"
export VERSION="$version" LDAI_VERSION="$version" LINUXDEPLOY_OUTPUT_VERSION="$version"
export UPDATE_INFORMATION="$update_info" LDAI_UPDATE_INFORMATION="$update_info"
cd /work
"$tools/linuxdeploy-07333c6-x86_64/AppRun" --verbosity 1 --appdir "$bundle/Bytescape.AppDir" --plugin gtk --output appimage
# Made here and not by the packer, so it is always there and always names the release file.
rm -f "$name.zsync"
zsyncmake -u "$name" -o "$name.zsync" "$name"
