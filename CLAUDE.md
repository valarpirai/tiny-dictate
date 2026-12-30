# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

TinyDictate is a macOS (Apple silicon) dictation app: Rust, Tauri 2 and tinyasr.
It records, recognizes on the machine and pastes into the front app.

## Commands

```sh
SIGN_IDENTITY="TinyDictate Local" ./bundle.sh   # release build in dist/TinyDictate.app
open dist/TinyDictate.app

cd src-tauri                     # all cargo commands run here
cargo test
cargo test history::             # one module
cargo test wildcard_characters   # one test by name
cargo clippy --all-targets

npm run css                      # from the root, after editing styles/main.css or classes in ui/main.*
```

Ignored tests need real models:

```sh
cargo test -- --ignored recognizes   # end to end on speech from `say`
TINYASR_MODELS=<folder of .gz models> cargo test -- --ignored every_language_exists
```

Always sign with that certificate (README, Build). An unsigned rebuild loses the
Accessibility permission and pasting stops.

Do not run `cargo fmt` on the whole tree. The code is not rustfmt formatted.

## Architecture

**One worker thread owns the dictation.** `dictation.rs` holds the mic stream,
the loaded models and the tinyasr `Session`. Everything reaches it as a `Msg`
on one channel: hotkey, icon click, menu, audio chunks, mic loss. A
`Session` borrows its `Models`, which is why they live on that thread.

**The flow of one dictation:** `audio.rs` to `resample.rs` (16 kHz mono) to
`Session` to `transcript.rs` to `deliver`. `decide()` picks paste, copy only,
skip (secure input) or nothing. Then history, clipboard save, Cmd+V, restore.

**Status flows one way.** The worker emits `Status` to the `overlay` window.
`ui/overlay.js` draws it and asks Rust to resize the window for the label.
The `main` window (History and Settings) calls commands in `app.rs`.

**macOS calls live in `macos.rs`.** Two are fragile:

- The overlay's window class is swapped to `NSPanel` so a click does not take
  focus from the app you are typing in.
- Right Option is not a registered shortcut. NSEvent monitors feed `tap.rs`,
  and are installed only once Accessibility is granted. Other hotkeys use the
  global-shortcut plugin.

**Models.** `catalog.rs` is generated: languages, pack files, checksums and
sizes at one pinned tinyasr commit. The commit also appears in `build.rs`.
The English pack is embedded with `include_bytes!`. `build.rs` downloads it into
`src-tauri/models/` (ignored by git) on the first build.

**One binary.** Tauri's `custom-protocol` feature and `build.rs` (which links
`Info.plist` into the executable) make plain `cargo build --release` enough.
The Tauri CLI is not used. `bundle.sh` only wraps and signs.

**`vendor/tinyasr` is a copy** of the upstream source. The crates.io release is
older and lacks custom words. Do not edit it.

## Rules

- Audio and text never leave the machine. Audio is never saved.
- Dictated text goes on the clipboard for this Mac only, not Universal Clipboard.
- A password field gets no paste and no history row.
- Esc cancels a running dictation: no paste and no history row.
- Inline comments use JSDoc form (`@param`, `@return`), with no HTML tags.
- Docs say what a thing does, in short plain sentences, under 250 lines each.
- The CSP blocks remote scripts and styles. `ui/main.css` is generated, so edit
  `styles/main.css`.
- History times are stored in UTC.

## Where to look

- `docs/architecture.md`: parts, threads and data flow.
- `README.md`: signing certificate, permissions, data folder.
- `docs/superpowers/specs/2026-12-30-dictation-app-design.md`: intended behavior.
