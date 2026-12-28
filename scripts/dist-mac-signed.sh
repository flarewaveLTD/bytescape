#!/bin/zsh
# Signed and notarized macOS build (Developer ID: Flarewave AI Limited, team 6YLH235G4V).
# Plain `npm run build` stays unsigned so anyone can build without our certificate.
# The disk image and the zip end up in release/.
#
# Secrets live outside the repo, on the release Mac:
#   SIGNING_DIR (default ~/.bytescape-signing): signing.keychain-db holding the Developer ID
#     identity, its keychain-password, and the developer-id.key/.cer/.p12 it came from.
#   ASC_DIR (default ~/.lastmile-macd/signing/default): asc-meta.json + AuthKey_<keyId>.p8,
#     the Flarewave App Store Connect API key, used for notarization.
#
# The identity comes from our keychain, which is on the search list only while this script runs.
set -euo pipefail

SIGNING_DIR=${SIGNING_DIR:-$HOME/.bytescape-signing}
ASC_DIR=${ASC_DIR:-$HOME/.lastmile-macd/signing/default}
KEYCHAIN="$SIGNING_DIR/signing.keychain-db"
export APPLE_SIGNING_IDENTITY="Developer ID Application: Flarewave AI Limited (6YLH235G4V)"

for f in "$KEYCHAIN" "$SIGNING_DIR/keychain-password" "$ASC_DIR/asc-meta.json"; do
  [[ -f $f ]] || { echo "missing $f" >&2; exit 1; }
done

key_id=$(node -e 'console.log(require(process.argv[1]).keyId)' "$ASC_DIR/asc-meta.json")
issuer=$(node -e 'console.log(require(process.argv[1]).issuerId)' "$ASC_DIR/asc-meta.json")
export APPLE_API_KEY_PATH="$ASC_DIR/AuthKey_${key_id}.p8"
export APPLE_API_KEY="$key_id"
export APPLE_API_ISSUER="$issuer"

original=("${(@f)$(security list-keychains -d user | sed -E 's/^ *"(.*)"$/\1/')}")
restore() { security list-keychains -d user -s "${original[@]}"; security lock-keychain "$KEYCHAIN" 2>/dev/null || true; }
trap restore EXIT
security unlock-keychain -p "$(<"$SIGNING_DIR/keychain-password")" "$KEYCHAIN"
security list-keychains -d user -s "$KEYCHAIN" "${original[@]}"

cd "$(dirname "$0")/.."
# Error messages name source files: without this, with the home folder of who built it.
export RUSTFLAGS="--remap-path-prefix=$HOME=~"
# On a busy Mac the system holds on to the new disk image for longer than Tauri waits. The app is signed
# and notarized by then, so only the image is made again, with more patience.
# After a stop at the image: scripts/dist-mac-signed.sh --image-only
finish_image() {
  local bundle=$PWD/target/release/bundle version=$(node -p 'require("./package.json").version')
  local name="Bytescape_${version}_aarch64.dmg"
  xcrun stapler validate "$bundle/macos/Bytescape.app"
  hdiutil info | awk '/^image-path/ { ours = index($0, "Bytescape_") } ours && /\/Volumes\// { print $1 }' | while read -r disk; do hdiutil detach "$disk"; done
  rm -f "$bundle"/macos/*.dmg
  sed -i '' 's/^MAXIMUM_UNMOUNTING_ATTEMPTS=.*/MAXIMUM_UNMOUNTING_ATTEMPTS=7/' "$bundle/dmg/bundle_dmg.sh"
  (cd "$bundle/macos" && "$bundle/dmg/bundle_dmg.sh" --volname Bytescape --icon Bytescape.app 180 170 --app-drop-link 480 170 \
    --window-size 660 400 --hide-extension Bytescape.app --volicon "$bundle/dmg/icon.icns" "$name" Bytescape.app)
  mv "$bundle/macos/$name" "$bundle/dmg/$name"
  codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$bundle/dmg/$name"
}
if [[ ${1:-} == --image-only ]]; then finish_image; else npm run build -- --bundles app,dmg || finish_image; fi

# Tauri notarizes the app, not the disk image around it: a download is checked as a whole.
version=$(node -p 'require("./package.json").version')
bundle=target/release/bundle
dmg="release/Bytescape-$version-arm64.dmg"
mkdir -p release
cp "$bundle/dmg/Bytescape_${version}_aarch64.dmg" "$dmg"
xcrun notarytool submit "$dmg" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" --wait
xcrun stapler staple "$dmg"
ditto -c -k --keepParent "$bundle/macos/Bytescape.app" "release/Bytescape-$version-arm64-mac.zip"
