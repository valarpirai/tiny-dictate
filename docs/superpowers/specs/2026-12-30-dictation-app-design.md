# TinyDictate: a dictation app for macOS

This app turns speech into text and pastes it where you are working.
It runs on your Mac. A small floating icon shows when it listens.

## Why

You want to dictate into other apps and keep a record of what went where.
Speech recognition stays on the machine.

## Goals

- Dictate into any Mac app with one key or one click.
- Show clearly when the mic is on.
- Let you pick the language.
- Keep a history: what you said, when, and where it was pasted.
- Work offline once the models are downloaded.

## Not doing

- Windows, Linux or mobile.
- Accounts or cloud sync.
- Transcribing audio files or recording meetings.
- Hold-to-talk, automatic language detection. These may come later.

Voice commands are described in `2026-12-31-voice-commands-design.md`.

## This app fails if

- It takes focus away from the app you are typing in.
- It sends audio or text off the machine.
- It loses a dictation.
- It leaves your clipboard changed after a paste.

## Constraints

- Rust and Tauri.
- One self-contained binary. `TinyDictate.app` wraps it for macOS permissions.
- macOS on Apple silicon. *(My call.)*
- tinyasr does speech recognition. It is Apache-2.0 licensed.
- One language per dictation. tinyasr cannot mix them.
- Audio into tinyasr is mono, 16 kHz, 32-bit float.
- Built and run on your own Mac. No App Store, notarizing or auto-update. *(My call.)*
- Signed with one local self-signed certificate, so macOS keeps the permissions
  across rebuilds. The app declares why it uses the mic. *(My call.)*

## Approaches

| Approach | How | Trade-off |
|---|---|---|
| **A. Rust does the work (picked)** | Rust records, recognizes, pastes, stores. Web view only draws. | Fast and works unfocused. More Rust. |
| B. Web view does the speech | Browser mic and tinyasr WebAssembly | Reuses the web demo. Slower. macOS may throttle it. |
| C. Mixed | Web view records, Rust recognizes | Easy mic. Audio crosses constantly. Same throttling risk. |

You picked A.

## What you see

### Floating icon and label

```
  ( mic )
  ( bars ) [ Listening  | so the plan is... ]
  ( dots ) [ Finishing                      ]
```

- The icon stays on top of other windows and on every desktop space.
- You drag it where you like. It remembers the position.
- Click starts. Click again stops.
- Right-click opens the same menu as the menu bar.
- The bars move with your voice.
- A label beside the icon shows the status: Listening, Finishing, Pasted,
  Copied (not pasted), Skipped (password field), Cancelled or an error.
- While listening, the label also shows the latest words. *(My call.)*
- The label hides a moment after the dictation ends. *(My call.)*
- An error turns the icon red.
- Clicking or dragging it never takes focus from the current app.

### Menu bar

Start or stop, pick language, open History, open Settings, quit.

### Settings

- Default language, chosen from the downloaded ones.
- Language models. Every pack in the tinyasr repository, marked built in,
  downloaded or available, with Download and Delete. The built-in pack cannot be
  deleted. Deleting the default language's pack switches back to English.
- Hotkey. The default is the **right Option** key. Tap it to start, tap again to stop.
  You can set another key combination. Invalid ones are refused. macOS cannot
  report every clash with other apps, so try a new hotkey once.
- A tap means right Option pressed and released alone. Holding it to type a
  special character does nothing. *(My call.)*
- Microphone. Default is the system mic.
- Custom words. One per line: names and jargon. *(My proposal.)*

### History

- Newest first. Each row has the time, app name, window title and text.
- Search by text or app. Copy a row. Delete a row. Clear all.
- Rows are cleared after 30 days. You can delete them sooner.

## How a dictation runs

1. You tap the hotkey or click the icon.
2. Rust opens the mic, resamples to 16 kHz and feeds a tinyasr `Session`.
3. The label shows Listening and the partial words.
4. You tap again. The session finishes and re-reads the last sentence with full context.
5. Rust notes the front app and its window title.
6. Rust saves the history row.
7. Rust saves the clipboard, sets the text, sends Cmd+V and restores the clipboard.

The text goes to the app that is in front when you stop.

**Esc** while listening or finishing cancels: no paste, no history row. Esc still
reaches the app in front. It needs Accessibility.
"Pasted" means Cmd+V was sent. The app cannot tell whether a text field took it.
If none did, copy the text from History. *(My call.)*

The clipboard entry is marked for this Mac only, so Universal Clipboard does not
send it to your other devices. *(My call.)*

The final text is every `Commit` event in order. A `Replace` event overrides them.

## Parts

| Part | This is what it does |
|---|---|
| `audio` | Records from the mic and resamples |
| `recognizer` | Wraps a tinyasr session. Audio in, text out |
| `models` | Downloads, checks and loads model files |
| `paste` | Finds the front app, pastes, restores the clipboard |
| `history` | Stores and searches rows in SQLite |
| `settings` | Reads and writes preferences |
| `dictation` | Runs the idle, listening, finishing states |
| `hotkey` | Watches for the right Option tap or your combination |
| `ui` | Floating icon, label, settings and history windows |

Recognition runs on its own thread so the icon never stalls.

## tinyasr

Copy `src/`, `include/`, `Cargo.toml` and `LICENSE` into `vendor/tinyasr`.
Use commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`.

- The crates.io release (0.1.0) is older and has no custom words.
- A git dependency would fetch over 1 GB of model files.

Custom words use `Session::set_context_phrases`.
They bias the result. They do not guarantee it.

## Models

The English pack (also Spanish, Italian and Portuguese), voice detection and the
paragraph model are inside the binary. It unpacks them on first launch.
Other packs download from the tinyasr repository at the commit above. Every
file is checked against a SHA-256 before it is unpacked. A failed or partial
download is discarded.

Each download is about 30 to 40 MB.

One model file can serve several languages. The language list comes from the
files in `models/`. Where two files cover a language, use:
`en` from `en-es-it-pt`, `bn` from `bn`, `fa` from `fa`. *(My call.)*
The default language is English.

## Data

History row: id, time (UTC), app name, window title, language, text, pasted (yes or no).
The History window shows local time.

History and settings live in the app's data folder. Audio is never saved.

Window titles and dictated text can be sensitive. They are stored unencrypted
on your Mac, protected only by your user account.

## Permissions

- **Microphone:** to record.
- **Accessibility:** to send Cmd+V, read the window title and watch for right Option.

A single modifier key cannot be a normal global shortcut, so the app watches key
events. macOS may also ask for **Input Monitoring**. The build confirms this first.

The app explains each and links to System Settings.

## When things go wrong

| Problem | What happens |
|---|---|
| No mic permission | Recording does not start. Message with a settings link. |
| No Accessibility permission | Text goes to the clipboard. Row marked not pasted. |
| No window title | Row keeps the app name. |
| Mic disconnects | Stop, and finish with what was heard. |
| Model missing or corrupt | Ask to download again. |
| Nothing was said | No paste, no history row. |
| Password field or secure input | No paste, no history row. The label says why. |

When a paste cannot happen, the text stays on the clipboard.
This is the one case where the clipboard is not restored.

## Testing

- Unit tests: resampler, event-to-text assembly, history, settings, state changes, right Option tap detection.
- A recorded WAV through the recognizer gives the expected text.
- By hand: paste into TextEdit, a browser, Slack and Terminal.

## Done when

- Tapping right Option in TextEdit, speaking and tapping again puts the text there.
- Dictating into a password field leaves no text and no history row.
- History shows that row with the time, app and window title.
- It works with the network off.
- The clipboard is the same before and after. Plain text must survive;
  images and files should too.

## Left to the builder

Front-end framework (keep it light), Rust crates, file layout, icon artwork,
colors and animation.
