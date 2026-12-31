# TinyDictate architecture

TinyDictate turns speech into text and pastes it into the front app.
It is one Rust process built on Tauri 2. Speech recognition is tinyasr.
This page says what each part does and how they talk.

## The picture

```
┌────────────────────────── INPUT ──────────────────────────┐
│  Right Option / hotkey    Floating icon    Menu    Esc    │
└────────────────────────────┬──────────────────────────────┘
                             │  Msg channel
                             ▼
┌───────────── DICTATION WORKER (one thread) ───────────────┐
│                                                           │
│   Microphone ──▶ Resample ──▶ tinyasr ──▶ Transcript      │
│                  16 kHz       Session         │           │
│                                               ▼           │
│                                            Deliver        │
└───────┬──────────────────────┬────────────────┬───────────┘
        │                      │                │
        ▼                      ▼                ▼
┌───────────────┐      ┌───────────────┐  ┌───────────────┐
│    History    │      │   Clipboard   │  │   Front app   │
│    SQLite     │      │ save, restore │  │     Cmd+V     │
└───────────────┘      └───────────────┘  └───────────────┘
```

The windows talk to Rust like this:

```
Worker ───────────── Status ─────────────▶ Floating icon and label
History and Settings window ── commands ──▶ app.rs
History and Settings window ◀── events ──── app.rs
```

## Parts

All Rust is in `src-tauri/src/`.

| File | This is what it does |
|---|---|
| `app.rs` | Builds windows, menu and hotkey. Serves commands from the pages |
| `dictation.rs` | Runs one dictation at a time and delivers the text |
| `audio.rs` | Records from the microphone |
| `resample.rs` | Mixes to mono and resamples to 16 kHz |
| `recognizer.rs` | Loads the models for a language |
| `transcript.rs` | Turns recognizer events into text |
| `command.rs` | Turns a "Jarvis" transcript into a command |
| `models.rs` | Unpacks, downloads, checks, lists and deletes models |
| `catalog.rs` | Generated list of languages, files and checksums |
| `macos.rs` | Every direct macOS call |
| `tap.rs` | Tells a right Option tap from typing |
| `history.rs` | Stores and searches past dictations |
| `settings.rs` | Reads and writes preferences |

The pages are in `ui/`. `overlay.*` is the floating icon and label.
`main.*` is History and Settings.

## Threads

- **Main thread:** Tauri, windows, menu and key monitors.
- **Dictation worker:** the mic stream, models and session.
- **Audio callback:** resamples each chunk and sends it to the worker.
- **History cleanup:** clears old rows every hour.
- **Short-lived:** model downloads, and the wait for Accessibility.

The worker owns the models because a tinyasr `Session` borrows them.
Work arrives as messages: `Toggle`, `Cancel`, `Audio`, `MicLost`, `Preload`.

## One dictation

1. A toggle arrives.
2. The worker checks the mic permission and that the model is there.
3. The mic starts first, so early words wait in the queue while models load.
4. Each chunk goes to the session. The label shows the words so far.
5. A second toggle stops the mic. The session finishes.
6. `decide()` picks what happens.

| Case | Result |
|---|---|
| Nothing said | Nothing |
| Password field or secure input | No paste, no command, no history |
| Starts with "Jarvis" | The command runs, saved as not pasted |
| No Accessibility | Text left on the clipboard, saved as not pasted |
| No text box focused | Discarded, saved as not pasted |
| Otherwise | Pasted and saved |

**Esc** cancels while listening or finishing.

To paste, the worker saves the clipboard, writes the text for this Mac only,
sends Cmd+V, waits half a second and restores. It skips the restore if
something else wrote to the clipboard in the meantime.

## Status and commands

The worker sends a `Status` with a state, text and loudness. The overlay draws it.
The states are `idle`, `listening`, `finishing`, `pasted`, `copied`, `skipped`,
`discarded`, `done`, `unknown`, `cancelled` and `error`.

The pages call Rust commands for settings, models and history.
Rust sends `changed`, `progress` and `tab` events back.

## macOS specifics

- The overlay window is swapped to an `NSPanel`, so a click does not steal focus.
- A lone modifier cannot be a global shortcut. NSEvent monitors watch for right
  Option and Esc. They start once Accessibility is granted.
- Other hotkeys use the Tauri global-shortcut plugin.
- The app has no Dock icon.

## Models

The English pack, voice detection and paragraph model are inside the binary.
They unpack on first launch. Other packs download from one pinned tinyasr commit.
Each file is checked against a SHA-256 before it is unpacked.

`vendor/tinyasr` is a copy of the upstream source. The published crate is older.

## Data

Everything is in `~/Library/Application Support/dev.local.TinyDictate`.

| Item | Holds |
|---|---|
| `models/` | Unpacked model files |
| `settings.json` | Language, hotkey, microphone, custom words, icon position |
| `history.db` | Time (UTC), app, window title, language, text, pasted |

History rows are cleared after 30 days. History is not encrypted.
Audio is never saved.
The network is used only to download models.

## Build

`cargo build --release` makes one binary. `build.rs` fetches the built-in model
and links `Info.plist` into it. `bundle.sh` wraps the binary in
`TinyDictate.app` and signs it. The Tauri CLI is not needed.
Tailwind compiles `styles/main.css` to `ui/main.css`, which is committed.

## Related

- `superpowers/specs/2026-12-30-dictation-app-design.md`: what it should do and why.
- `../README.md`: build, signing and use.
