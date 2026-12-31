# Voice Commands Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Run "Jarvis" voice commands, and discard dictation when no text box is focused.

**Architecture:** A pure `command` module parses the finished transcript. The dictation worker picks between command, paste, copy and discard. All new macOS calls go in `macos.rs`.

**Tech Stack:** Rust 2024, Tauri 2, objc2, core-graphics. No new crates.

**Spec:** `docs/superpowers/specs/2026-12-31-voice-commands-design.md`

## Global Constraints

- Work on branch `voice-commands`, not `main`.
- Run cargo commands in `src-tauri`. Do not run `cargo fmt`.
- Inline comments use JSDoc form (`@param`, `@return`), with no HTML tags.
- Do not edit `vendor/tinyasr`.
- A password field gets no command, no paste and no history row.
- Esc cancels: no command, no paste, no history row.
- Docs use short plain sentences and stay under 250 lines.
- End commit messages with `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>`.

## Review Focus

- A sentence that only mentions Jarvis ("ask Jarvis to open it") must dictate. Task 1.
- "Jarvis" alone, or "Jarvis open", must say Unknown command, not crash. Task 1.
- A target that looks like an option or script ("open -n", "open a; rm") must not reach `open`. Task 1.
- "zoom" must find `zoom.us`. Task 1.
- An app that reports no focused element must still get the paste. Task 3.

---

### Task 1: Command parser

**Files:**
- Create: `src-tauri/src/command.rs`
- Modify: `src-tauri/src/lib.rs` (add `pub mod command;`)

**Interfaces:**
- Produces:
  - `pub const WAKE_WORD: &str = "Jarvis";`
  - `pub enum Command { OpenApp(String), OpenUrl(String), Tab(u8), NextScreen }`
  - `pub enum Parsed { Dictation, Unknown, Run(Command) }`, both deriving `Debug, PartialEq`
  - `pub fn is_command(text: &str) -> bool`
  - `pub fn parse(text: &str, apps: &[String]) -> Parsed`

**Rules:**
- Split on whitespace, trim non-alphanumerics from each end of a word, lowercase.
- The first word is `jarvis`, `jervis` or `jarvus`, or it is `Dictation`.
- Verbs: `open`, `goto`, `go to`, `switch to`. Drop a `the` after the verb.
- `<ordinal> tab`: `first`..`eighth` or `1st`..`8th` give `Tab(1..=8)`, `last` gives `Tab(9)`.
- `next screen` gives `NextScreen`.
- Otherwise try, in order: app, site, address.
- App: the name equals the target, or ends with a space and the target, or equals it before its first `.`. Exact wins, then the shortest name. `OpenApp` holds the name as installed.
- Sites (target words joined with no space): `youtube`, `google`, `github` give `https://<name>.com`; `gmail` gives `https://mail.google.com`.
- Address: replace ` dot ` with `.`. It must be one word of `a-z 0-9 - . /`, start with a letter or digit, and have a `.` followed by two or more letters. Gives `https://<address>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;

    fn run(text: &str) -> Parsed {
        let apps = ["Google Chrome", "Safari", "zoom.us", "Microsoft Teams"].map(String::from);
        parse(text, &apps)
    }

    #[test]
    fn only_a_leading_wake_word_makes_a_command() {
        assert_eq!(run("Open the door."), Parsed::Dictation);
        assert_eq!(run("Ask Jarvis to open Chrome."), Parsed::Dictation);
        assert_eq!(run(""), Parsed::Dictation);
        assert!(is_command("Jervis, open Chrome."));
        assert_eq!(run("Jarvis."), Parsed::Unknown);
        assert_eq!(run("Jarvis, open."), Parsed::Unknown);
        assert_eq!(run("Jarvis, make coffee."), Parsed::Unknown);
    }

    #[test]
    fn opens_apps_sites_and_addresses() {
        let chrome = Parsed::Run(OpenApp("Google Chrome".into()));
        assert_eq!(run("Jarvis, open Chrome."), chrome);
        assert_eq!(run("Jarvus switch to Google Chrome"), chrome);
        assert_eq!(run("Jarvis, open Zoom."), Parsed::Run(OpenApp("zoom.us".into())));
        assert_eq!(run("Jarvis, open YouTube."), Parsed::Run(OpenUrl("https://youtube.com".into())));
        assert_eq!(run("Jarvis, goto google.com."), Parsed::Run(OpenUrl("https://google.com".into())));
        assert_eq!(run("Jarvis, go to google dot com"), Parsed::Run(OpenUrl("https://google.com".into())));
    }

    #[test]
    fn switches_tabs_and_screens() {
        assert_eq!(run("Jarvis, switch to first tab."), Parsed::Run(Tab(1)));
        assert_eq!(run("Jarvis, switch to the 3rd tab"), Parsed::Run(Tab(3)));
        assert_eq!(run("Jarvis switch to last tab"), Parsed::Run(Tab(9)));
        assert_eq!(run("Jarvis, goto next screen."), Parsed::Run(NextScreen));
    }

    #[test]
    fn options_and_shell_text_are_not_targets() {
        assert_eq!(run("Jarvis open -n"), Parsed::Unknown);
        assert_eq!(run("Jarvis open a; rm x.com"), Parsed::Unknown);
    }
}
```

- [ ] **Step 2:** Run `cargo test command::`. Expected: FAIL to compile, `parse` not found.
- [ ] **Step 3:** Implement the interfaces and rules in `command.rs`.
- [ ] **Step 4:** Run `cargo test command::`. Expected: 4 passed.
- [ ] **Step 5:** Commit `feat: parse Jarvis voice commands`.

---

### Task 2: macOS calls

**Files:**
- Modify: `src-tauri/src/macos.rs`

**Interfaces:**
- Produces:
  - `pub fn installed_apps() -> Vec<String>`: `.app` names without the suffix.
  - `pub fn open(args: &[&str]) -> Result<(), String>`: runs `/usr/bin/open`, no shell. A failed exit is an error.
  - `pub fn send_tab(n: u8) -> Result<(), String>`: Cmd+1..9.
  - `pub fn send_next_screen() -> Result<(), String>`: Ctrl+Right.
  - `pub fn focused_role() -> Option<String>`: `AXRole` of the front app's `AXFocusedUIElement`.

**Details:**
- `installed_apps` reads `/Applications`, `/System/Applications`, `/System/Applications/Utilities` and `~/Applications`, and adds `Finder`.
- Make a private `send_key(code: u16, flags: CGEventFlags)` from `send_paste`; all three senders use it.
- Key codes for 1 to 9: `18, 19, 20, 21, 23, 22, 26, 28, 25`. Right arrow: `124`.
- Ctrl+Right also needs the flags `CGEventFlagSecondaryFn` and `CGEventFlagNumericPad`.
- Make a private `string_attribute(element, name) -> Option<String>` from `window_title` and reuse it. Release every element you own.

- [ ] **Step 1: Write the failing test** in the `tests` module of `macos.rs`

```rust
#[test]
fn finds_installed_apps() {
    let apps = installed_apps();
    for name in ["Safari", "Terminal", "Finder"] {
        assert!(apps.iter().any(|a| a == name), "{name}");
    }
}
```

- [ ] **Step 2:** Run `cargo test finds_installed_apps`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement the five functions.
- [ ] **Step 4:** Run `cargo test macos::`. Expected: 2 passed.
- [ ] **Step 5:** Commit `feat: open apps, send keys and read the focused element`.

---

### Task 3: Wire it into dictation

**Files:**
- Modify: `src-tauri/src/dictation.rs`, `src-tauri/src/app.rs` (status callback, near line 350), `ui/overlay.js` (`NAMES`)

**Interfaces:**
- Consumes: Tasks 1 and 2.
- Produces: `pub fn decide(text: &str, secure: bool, trusted: bool, role: Option<&str>) -> Outcome`, with new variants `Outcome::Run` and `Outcome::Discard`.

**Order in `decide`:** empty, secure, `command::is_command`, not trusted, role not for typing, paste.

**Not for typing:** `AXButton`, `AXList`, `AXTable`, `AXOutline`, `AXImage`, `AXMenuItem`, `AXCheckBox`, `AXStaticText`, `AXScrollArea`, `AXWebArea`. Any other role, or none, is typing.

**In `dictate`:** add `command::WAKE_WORD` to the context phrases.

**In `deliver`:** `Run` and `Discard` write a history row with `pasted: false` first, and never touch the clipboard.

| Result | Status state | Status text |
|---|---|---|
| Discard | `discarded` | `No text box focused` |
| `Parsed::Unknown` | `unknown` | the transcript |
| `OpenApp(name)` | `done` | `Opened <name>` |
| `OpenUrl(url)` | `done` | `Opened <url>` |
| `Tab(n)` | `done` | `Tab <n>`, or `Last tab` for 9 |
| `NextScreen` | `done` | `Next screen` |
| `Tab` or `NextScreen` without Accessibility | error | `Allow Accessibility to send keys` |

- [ ] **Step 1: Write the failing tests.** Replace `nothing_said_or_a_password_field_delivers_nothing`

```rust
#[test]
fn nothing_said_or_a_password_field_delivers_nothing() {
    assert_eq!(decide("", false, true, None), Outcome::Nothing);
    assert_eq!(decide("secret", true, true, None), Outcome::SkipSecure);
    assert_eq!(decide("Jarvis open Chrome", true, true, None), Outcome::SkipSecure);
}

#[test]
fn commands_paste_copy_or_discard() {
    assert_eq!(decide("Jarvis, open Chrome.", false, false, Some("AXButton")), Outcome::Run);
    assert_eq!(decide("hi", false, false, Some("AXButton")), Outcome::CopyOnly);
    assert_eq!(decide("hi", false, true, Some("AXButton")), Outcome::Discard);
    assert_eq!(decide("hi", false, true, Some("AXWebArea")), Outcome::Discard);
    assert_eq!(decide("hi", false, true, Some("AXTextArea")), Outcome::Paste);
    assert_eq!(decide("hi", false, true, Some("AXGroup")), Outcome::Paste);
    assert_eq!(decide("hi", false, true, None), Outcome::Paste);
}
```

- [ ] **Step 2:** Run `cargo test dictation::`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement `decide` and the delivery table. Call `installed_apps` only for `Run`.
- [ ] **Step 4:** In `app.rs`, refresh History for `done`, `discarded` and `unknown` too.
- [ ] **Step 5:** In `overlay.js`, add `done: 'Done'`, `discarded: 'Discarded'`, `unknown: 'Unknown command'`.
- [ ] **Step 6:** Run `cargo test` and `cargo clippy --all-targets`. Expected: all pass, no new warnings.
- [ ] **Step 7:** Commit `feat: run voice commands and discard without a text box`.

---

### Task 4: Docs and hand check

**Files:**
- Modify: `README.md`, `docs/architecture.md`, `docs/superpowers/specs/2026-12-30-dictation-app-design.md`

- [ ] **Step 1:** README: list the commands and the discard rule.
- [ ] **Step 2:** Architecture: add `command.rs` to Parts and the two new cases to the delivery table.
- [ ] **Step 3:** Main spec: remove "voice commands" from "Not doing" and link the new spec.
- [ ] **Step 4:** Run `SIGN_IDENTITY="TinyDictate Local" ./bundle.sh && open dist/TinyDictate.app`. Expected: `Built dist/TinyDictate.app`.
- [ ] **Step 5:** Ask the user to speak each command from the spec table.
- [ ] **Step 6:** Ask the user to dictate in Chrome (page and address bar), Google Docs, Slack, VS Code, Terminal, TextEdit and the Finder desktop. Text boxes paste; the page and desktop say Discarded. If an app is wrong, adjust the role list and its test.
- [ ] **Step 7:** Commit `docs: describe voice commands`.
