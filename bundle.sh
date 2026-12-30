#!/bin/sh
# Builds the single binary and wraps it in Dictate.app, so macOS grants permissions to Dictate itself.
# Set SIGN_IDENTITY to a certificate name to keep permissions across rebuilds.
set -eu
cd "$(dirname "$0")"
(cd src-tauri && cargo build --release)
app=dist/Dictate.app/Contents
mkdir -p "$app/MacOS"
cp src-tauri/target/release/dictate "$app/MacOS/dictate"
cp src-tauri/Info.plist "$app/Info.plist"
codesign --force --sign "${SIGN_IDENTITY:--}" dist/Dictate.app
echo "Built dist/Dictate.app"
