# TinyDictate

This app turns speech into text on your Mac and pastes it where you are working.
It is one binary. The English model is inside it.

## Build

You need Rust 1.91 or newer and the Xcode command line tools.

### 1. Create a signing certificate (once)

macOS ties permissions to the app's signature. Without a certificate, every
rebuild loses them and pasting stops working.

1. Open Keychain Access, then Certificate Assistant, then Create a Certificate.
2. Name it `TinyDictate Local`. Type: Self Signed Root. Certificate type: Code Signing.

### 2. Build and open

```sh
SIGN_IDENTITY="TinyDictate Local" ./bundle.sh
open dist/TinyDictate.app
```

Sign every build this way. Grant the permissions once after the first signed build.

The first build downloads the built-in model (about 35 MB).
The bare binary is `src-tauri/target/release/TinyDictate`. Run it from a terminal and
macOS gives the permissions to the terminal. Use the app to give them to TinyDictate.

### If pasting stops after a rebuild

The build was not signed with the certificate. Quit the app, then:

```sh
tccutil reset Accessibility dev.local.TinyDictate
```

Open the app and turn it on again under Privacy and Security, Accessibility.

## Permissions

- **Microphone:** to record.
- **Accessibility:** to paste, read the window title and see the right Option key.

## Use

- Tap **right Option** to start. Tap again to stop. Or click the floating icon.
- Press **Esc** while listening or finishing to cancel. Nothing is pasted or saved.
- Drag the icon to move it.
- The menu bar icon opens History and Settings. So does a right-click on the floating icon.
- Settings downloads and deletes language models and picks the default language.
- If no text box is focused, the text is **Discarded**. It stays in History.

## Voice commands

Start a dictation with "Jarvis" to run a command.

| Say | What happens |
|---|---|
| "Jarvis, open Chrome" or "switch to Chrome" | Opens the app |
| "Jarvis, open YouTube" | Opens youtube, google, gmail or github |
| "Jarvis, goto google.com" | Opens the address |
| "Jarvis, switch to first tab" (to eighth, or last) | Sends Cmd+1 to Cmd+9 |
| "Jarvis, goto next screen" | Moves to the next desktop space |

Tab and screen commands need Accessibility. The next screen command needs the
Mission Control shortcut Ctrl+Right to be on. A password field runs no command.

## Where things are kept

`~/Library/Application Support/dev.local.TinyDictate` holds models, settings and history.
History is cleared after 30 days. It is not encrypted. Audio is never saved.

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

## Credits

Speech recognition is [tinyasr](https://github.com/dkaraush/tinyasr) by
[dkaraush](https://github.com/dkaraush). This app uses its library, copied into
`vendor/tinyasr`, and its models. Both are licensed under Apache 2.0.

As tinyasr states, its models were trained mainly on
[YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (CC BY 3.0), and voice
detection uses [Silero VAD](https://github.com/snakers4/silero-vad) (MIT).
