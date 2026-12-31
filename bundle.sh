#!/bin/sh
# Builds the single binary and wraps it in TinyDictate.app, so macOS grants permissions to TinyDictate itself.
# Set SIGN_IDENTITY to a certificate name to keep permissions across rebuilds.
set -eu
cd "$(dirname "$0")"
(cd src-tauri && cargo build --release)
app=dist/TinyDictate.app/Contents
mkdir -p "$app/MacOS"
cp src-tauri/target/release/TinyDictate "$app/MacOS/TinyDictate"
cp src-tauri/Info.plist "$app/Info.plist"
keychain="$PWD/.signing/tinydictate.keychain-db"
if [ "${SIGN_IDENTITY:-TinyDictate Local}" = "TinyDictate Local" ] && [ -f "$keychain" ]; then
  # A certificate kept in the repo (ignored by git). codesign only finds it while its keychain is listed.
  before=$(security list-keychains -d user | tr -d '"')
  trap 'security list-keychains -d user -s $before' EXIT
  security list-keychains -d user -s "$keychain" $before
  security unlock-keychain -p "$(cat .signing/password)" "$keychain"
  SIGN_IDENTITY="TinyDictate Local"
fi
codesign --force --sign "${SIGN_IDENTITY:--}" dist/TinyDictate.app
echo "Built dist/TinyDictate.app"
