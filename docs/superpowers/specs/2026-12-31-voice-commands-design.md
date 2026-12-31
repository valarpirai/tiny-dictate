# Voice commands

Say "Jarvis" first and the app does what you ask. Say anything else and it
dictates as before. Dictation with no text box focused is discarded.

## Why

You want to open apps and sites and move around without typing or clicking.

## Commands

| You say, after "Jarvis" | What happens |
|---|---|
| open / switch to / goto *app name* | Opens the app, or brings it to the front |
| open / switch to / goto *web address* | Opens it in the default browser |
| open / goto *youtube, google, gmail, github* | Opens that site |
| switch to *first* to *eighth* tab, or *last* tab | Sends Cmd+1 to 8, or Cmd+9, to the front app |
| goto next screen | Moves to the next desktop space (Ctrl+Right) |

"Go to" and "goto" mean the same.

## Matching

- The command starts with "Jarvis". Case and punctuation do not matter.
- "Jervis" and "Jarvus" count too. "Jarvis" is added to the custom words.
- An installed app wins over a site name.
- "Chrome" finds "Google Chrome": a spoken name may match the end of an app name.
- "google dot com" reads as "google.com".

## What happens to a dictation

The first row that fits wins.

| Case | Result | History |
|---|---|---|
| Nothing said | Nothing | No |
| Password field or secure input | Nothing, commands included | No |
| Starts with "Jarvis" | Run the command | Not pasted |
| No Accessibility | Text left on the clipboard | Not pasted |
| Focus is not a text box | Label says **Discarded**. Clipboard untouched | Not pasted |
| Otherwise | Paste | Pasted |

- An unknown command shows "Unknown command" and pastes nothing.
- A command that works shows what it did, such as "Opened Google Chrome".
- Tab and screen commands need Accessibility. Without it the label says so.
- Esc cancels a command like any dictation.

## Finding a text box

The app reads the focused element when you stop.

- It discards when the element is clearly not for typing: a button, list,
  table, outline, image, menu item, checkbox, static text, scroll area or a
  web page with no field focused.
- It pastes in every other case, including when the app reports nothing.

Apps report this differently. Check by hand in Chrome (page and address bar),
Google Docs, Slack, VS Code, Terminal, TextEdit and the Finder desktop.

## Approaches

| Approach | Trade-off |
|---|---|
| **A. Fixed verbs, any target (picked)** | Small and predictable. New actions need a code change |
| B. Your own command list in Settings | You add shortcuts. More screen and storage work |
| C. Local language model | Takes free wording. Big download, delay, wrong guesses |

You picked A. A language model may come later.

## Not doing

- Settings for commands or for the wake word.
- Moving windows between monitors.
- Listening for "Jarvis" while the mic is off. You still start with the hotkey.

## Parts

- A new `command` module turns a transcript into a command. It has unit tests.
- `macos.rs` opens apps and addresses, sends keys and reads the focused element.
- `dictation.rs` chooses between command, paste and discard.
- `ui/overlay.js` shows the new states.
- The main spec and `docs/architecture.md` are updated to match.
