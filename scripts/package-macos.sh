#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
stage=${1:?Specify an empty staging directory}
notes=${2:-"Launchpad for macOS"}
mkdir -p "$stage"
if [[ -n $(ls -A "$stage") ]]; then
  echo "Choose an empty staging directory. Existing packages are never overwritten." >&2
  exit 1
fi
override=$(node -e '
  const pubkey = require("node:fs").readFileSync("release.pub", "utf8").trim();
  if (!Buffer.from(pubkey, "base64").toString().startsWith("untrusted comment: minisign public key")) {
    throw new Error("Invalid public updater key");
  }
  console.log(JSON.stringify({plugins:{updater:{pubkey}}}));
')
./frontend/node_modules/.bin/tauri build --ci -c tauri.production.conf.json -c "$override" \
  --target universal-apple-darwin -- --locked --no-default-features
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD

bundle="${CARGO_TARGET_DIR:-target}/universal-apple-darwin/release/bundle"
app="$bundle/macos/Launchpad.app"
archive="$app.tar.gz"
plist="$app/Contents/Info.plist"
version=$(plutil -extract CFBundleShortVersionString raw "$plist")
[[ $(plutil -extract CFBundleIdentifier raw "$plist") == com.xlusyo.launchpad ]] || { echo "Unexpected application identifier." >&2; exit 1; }
lipo "$app/Contents/MacOS/launchpad" -verify_arch arm64 x86_64
codesign --verify --deep --strict "$app"
dmg="$bundle/dmg/Launchpad_${version}_universal.dmg"
hdiutil verify "$dmg"
cp "$dmg" "$stage/Launchpad.dmg"
cp "$archive" "$archive.sig" "$stage/"
node scripts/release-metadata.mjs "$stage" "$version" "$notes"
cargo run --quiet --locked --example verify_update --no-default-features --features production -- "$stage"
