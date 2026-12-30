#!/bin/sh
# Builds the single binary and wraps it in tinydictate.app, so macOS grants permissions to tinydictate itself.
# Set SIGN_IDENTITY to a certificate name to keep permissions across rebuilds.
set -eu
cd "$(dirname "$0")"
(cd src-tauri && cargo build --release)
app=dist/tinydictate.app/Contents
mkdir -p "$app/MacOS"
cp src-tauri/target/release/tinydictate "$app/MacOS/tinydictate"
cp src-tauri/Info.plist "$app/Info.plist"
codesign --force --sign "${SIGN_IDENTITY:--}" dist/tinydictate.app
echo "Built dist/tinydictate.app"
