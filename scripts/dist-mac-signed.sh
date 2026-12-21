#!/bin/zsh
# Signed and notarized macOS build (Developer ID: Flarewave AI Limited, team 6YLH235G4V).
# Plain `npm run dist:mac` stays ad-hoc signed so anyone can build without our certificate.
#
# Secrets live outside the repo, on the release Mac:
#   SIGNING_DIR (default ~/.bytescape-signing): signing.keychain-db holding the Developer ID
#     identity, its keychain-password, and the developer-id.key/.cer/.p12 it came from.
#   ASC_DIR (default ~/.lastmile-macd/signing/default): asc-meta.json + AuthKey_<keyId>.p8,
#     the Flarewave App Store Connect API key, used for notarization.
#
# electron-builder's own CSC_LINK import fails on this Mac (its temporary keychain rejects
# its own password in set-key-partition-list), so the identity comes from our keychain,
# which is on the search list only while this script runs.
set -euo pipefail

SIGNING_DIR=${SIGNING_DIR:-$HOME/.bytescape-signing}
ASC_DIR=${ASC_DIR:-$HOME/.lastmile-macd/signing/default}
KEYCHAIN="$SIGNING_DIR/signing.keychain-db"
IDENTITY="Flarewave AI Limited (6YLH235G4V)"

for f in "$KEYCHAIN" "$SIGNING_DIR/keychain-password" "$ASC_DIR/asc-meta.json"; do
  [[ -f $f ]] || { echo "missing $f" >&2; exit 1; }
done

key_id=$(node -e 'console.log(require(process.argv[1]).keyId)' "$ASC_DIR/asc-meta.json")
issuer=$(node -e 'console.log(require(process.argv[1]).issuerId)' "$ASC_DIR/asc-meta.json")
export APPLE_API_KEY="$ASC_DIR/AuthKey_${key_id}.p8"
export APPLE_API_KEY_ID="$key_id"
export APPLE_API_ISSUER="$issuer"
export CSC_IDENTITY_AUTO_DISCOVERY=true
unset CSC_LINK CSC_KEY_PASSWORD

original=("${(@f)$(security list-keychains -d user | sed -E 's/^ *"(.*)"$/\1/')}")
restore() { security list-keychains -d user -s "${original[@]}"; security lock-keychain "$KEYCHAIN" 2>/dev/null || true; }
trap restore EXIT
security unlock-keychain -p "$(<"$SIGNING_DIR/keychain-password")" "$KEYCHAIN"
security list-keychains -d user -s "$KEYCHAIN" "${original[@]}"

cd "$(dirname "$0")/.."
npm run build
npx electron-builder --mac dmg zip \
  -c.mac.identity="$IDENTITY" \
  -c.mac.hardenedRuntime=true \
  -c.mac.notarize=true
