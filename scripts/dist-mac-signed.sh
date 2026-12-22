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
npm run build -- --bundles app,dmg

# Tauri notarizes the app, not the disk image around it: a download is checked as a whole.
version=$(node -p 'require("./package.json").version')
bundle=target/release/bundle
dmg="release/Bytescape-$version-arm64.dmg"
mkdir -p release
cp "$bundle/dmg/Bytescape_${version}_aarch64.dmg" "$dmg"
xcrun notarytool submit "$dmg" --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER" --wait
xcrun stapler staple "$dmg"
ditto -c -k --keepParent "$bundle/macos/Bytescape.app" "release/Bytescape-$version-arm64-mac.zip"
