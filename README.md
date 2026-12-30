# Dictate

This app turns speech into text on your Mac and pastes it where you are working.
It is one binary. The English model is inside it.

## Build

You need Rust 1.91 or newer and the Xcode command line tools.

```sh
./bundle.sh
open dist/Dictate.app
```

The first build downloads the built-in model (about 35 MB).
The bare binary is `src-tauri/target/release/dictate`. Run it from a terminal and
macOS gives the permissions to the terminal. Use the app to give them to Dictate.

## Keep permissions across rebuilds

macOS ties permissions to the signature. Without a certificate, each rebuild loses them.

1. Open Keychain Access, then Certificate Assistant, then Create a Certificate.
2. Name it `Dictate Local`. Type: Self Signed Root. Certificate type: Code Signing.
3. Build with `SIGN_IDENTITY="Dictate Local" ./bundle.sh`.

After a rebuild without it, remove Dictate from the Accessibility list and add it again.

## Permissions

- **Microphone:** to record.
- **Accessibility:** to paste, read the window title and see the right Option key.

## Use

- Tap **right Option** to start. Tap again to stop. Or click the floating icon.
- Drag the icon to move it.
- The menu bar icon opens History and Settings.
- Settings downloads and deletes language models and picks the default language.

## Where things are kept

`~/Library/Application Support/dev.local.dictate` holds models, settings and history.
History is not encrypted. Audio is never saved.

## Test

```sh
cd src-tauri
cargo test
cargo test -- --ignored recognizes   # recognizes speech made by the system voice
```

Design: `docs/superpowers/specs/2026-12-30-dictation-app-design.md`
