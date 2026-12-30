# Dictation app build plan

**Goal:** A macOS dictation app that pastes speech into the front app.

**Spec:** `docs/superpowers/specs/2026-12-30-dictation-app-design.md`

**Architecture:** One Rust worker thread owns the mic, the models and the session.
The web view only draws. macOS calls live in `macos.rs`.

**Tech:** Tauri 2, vendored tinyasr, cpal, rusqlite, ureq, objc2. Plain HTML and JS.

**Execution:** In one session. One commit at the end, as requested.

## Global constraints

- macOS, Apple silicon. Audio to tinyasr is mono 16 kHz f32.
- Audio and text never leave the machine. Audio is never saved.
- Right Option tap toggles by default.
- Secure input: no paste, no history row.
- Clipboard is restored, except when a paste cannot happen.
- Clipboard writes of dictated text are current-host only.
- Source comments use JSDoc format, with no HTML tags.

## Review focus

1. Right Option held while typing a character: no toggle.
2. A damaged or partial download: rejected, nothing kept.
3. A clipboard changed by you during a paste: not overwritten.
4. Nothing said: no paste, no row.
5. Search text with `%` or `_`: matched literally.

## Tasks

Each task: write the test, see it fail, write the code, see it pass.
All code is in `src-tauri/src/`.

### 1. Pure logic

- `transcript.rs`: `Transcript::apply(&Event)`, `text() -> String`, `preview() -> String`.
  Commits append, Replace overrides, `join` and newline words take no space.
- `resample.rs`: `Resampler::new(rate, channels)`, `push(&[f32]) -> Vec<f32>`.
  One second in gives 16000 samples out, within 100. Stereo is averaged.
- `tap.rs`: `TapDetector::feed(Key) -> bool`. Covers review focus 1.
- `history.rs`: `History::open`, `add`, `list(query)`, `delete`, `clear`. Covers 5.
- `settings.rs`: `Settings::load(dir)`, `save(dir)`. A broken file gives defaults.

### 2. Speech

- `models.rs`: `LANGUAGES` table, `is_ready(dir, lang)`,
  `download(dir, lang, progress)`. Checks SHA-256 before unzip. Covers 2.
- `recognizer.rs`: `load(dir, lang) -> Models`.
- Test: speech made with `say` is recognized. Needs a downloaded model.

### 3. macOS

- `macos.rs`: secure input, Accessibility, mic status, front app and title,
  pasteboard save, write and restore, Cmd+V, key monitor, non-activating panel.
- Test: pasteboard round trip on a private pasteboard. Covers 3.

### 4. App

- `dictation.rs`: worker thread. `decide(text, secure, trusted) -> Outcome`. Covers 4.
- `audio.rs`: cpal input to the worker.
- `app.rs`: windows, tray, hotkey, commands.
- `ui/`: overlay with icon and label; History and Settings window.

### 5. Verify and commit

- `cargo test`, then `cargo tauri build`.
- Launch the app and check both windows.
- `README.md`: build, signing certificate, permissions.
- `git init`, commit.

## By hand, by you

Granting permissions and speaking into TextEdit, a browser, Slack and Terminal.
