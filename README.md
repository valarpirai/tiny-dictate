# TinyDictate

This app turns speech into text on your Mac and pastes it where you are working.
It is one binary. The English model is inside it.

## Build

You need Rust 1.91 or newer and the Xcode command line tools.

```sh
./bundle.sh
open dist/TinyDictate.app
```

The first build downloads the built-in model (about 35 MB).
The bare binary is `src-tauri/target/release/tinydictate`. Run it from a terminal and
macOS gives the permissions to the terminal. Use the app to give them to TinyDictate.

## Keep permissions across rebuilds

macOS ties permissions to the signature. Without a certificate, each rebuild loses them.

1. Open Keychain Access, then Certificate Assistant, then Create a Certificate.
2. Name it `TinyDictate Local`. Type: Self Signed Root. Certificate type: Code Signing.
3. Build with `SIGN_IDENTITY="TinyDictate Local" ./bundle.sh`.

After a rebuild without it, remove TinyDictate from the Accessibility list and add it again.

## Permissions

- **Microphone:** to record.
- **Accessibility:** to paste, read the window title and see the right Option key.

## Use

- Tap **right Option** to start. Tap again to stop. Or click the floating icon.
- Press **Esc** while listening or finishing to cancel. Nothing is pasted or saved.
- Drag the icon to move it.
- The menu bar icon opens History and Settings. So does a right-click on the floating icon.
- Settings downloads and deletes language models and picks the default language.

## Where things are kept

`~/Library/Application Support/dev.local.tinydictate` holds models, settings and history.
History is not encrypted. Audio is never saved.

## Change the window theme

The History and Settings window uses Tailwind. Edit `styles/main.css`, then:

```sh
npm install
npm run css
```

This writes `ui/main.css`, which is committed. A normal build does not need Node.

## Test

```sh
cd src-tauri
cargo test
cargo test -- --ignored recognizes   # recognizes speech made by the system voice
```

Design: `docs/superpowers/specs/2026-12-30-dictation-app-design.md`
