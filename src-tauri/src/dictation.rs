//! The worker thread that records, recognizes and delivers one dictation at a time.

use crate::command::{self, Command, Parsed};
use crate::history::{Entry, History};
use crate::settings::Settings;
use crate::transcript::Transcript;
use crate::{audio, macos, recognizer};
use objc2_app_kit::NSPasteboard;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tinyasr::{DEFAULT_CONTEXT_SCORE, Models, Session};

/** Time the front app gets to read the clipboard before it is restored. */
const PASTE_WAIT: Duration = Duration::from_millis(500);

pub enum Msg {
    Toggle,
    /** Esc: throw the current dictation away. */
    Cancel,
    Audio(Vec<f32>),
    MicLost,
    Preload,
}

/** What the label shows. */
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /** idle, listening, finishing, pasted, copied, skipped, discarded, done, unknown, cancelled or error. */
    pub state: &'static str,
    pub text: String,
    /** Loudness from 0 to 1. */
    pub level: f32,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Nothing,
    SkipSecure,
    CopyOnly,
    Paste,
    /** The text starts with the wake word. */
    Run,
    /** No text box is focused. */
    Discard,
}

/** Focused element roles that take no typing. */
const NOT_FOR_TYPING: [&str; 10] = [
    "AXButton",
    "AXList",
    "AXTable",
    "AXOutline",
    "AXImage",
    "AXMenuItem",
    "AXCheckBox",
    "AXStaticText",
    "AXScrollArea",
    "AXWebArea",
];

/**
 * @param text the transcript @param secure secure input is on @param trusted Accessibility granted
 * @param role role of the focused element, if the app reports one
 */
pub fn decide(text: &str, secure: bool, trusted: bool, role: Option<&str>) -> Outcome {
    if text.is_empty() {
        Outcome::Nothing
    } else if secure {
        Outcome::SkipSecure
    } else if command::is_command(text) {
        Outcome::Run
    } else if !trusted {
        Outcome::CopyOnly
    } else if role.is_some_and(|r| NOT_FOR_TYPING.contains(&r)) {
        Outcome::Discard
    } else {
        Outcome::Paste
    }
}

/**
 * Looks for a cancel among the messages that arrived while the worker was busy. The rest are queued again.
 * @param rx the message queue @param tx its sender @return true if a cancel was waiting
 */
fn cancel_queued(rx: &Receiver<Msg>, tx: &Sender<Msg>) -> bool {
    let waiting: Vec<Msg> = rx.try_iter().collect();
    let mut cancelled = false;
    for msg in waiting {
        match msg {
            Msg::Cancel => cancelled = true,
            // Audio belongs to the dictation that just ended.
            Msg::Audio(_) | Msg::MicLost => {}
            other => drop(tx.send(other)),
        }
    }
    cancelled
}

pub struct Worker {
    pub dir: PathBuf,
    pub settings: Arc<Mutex<Settings>>,
    pub history: Arc<Mutex<History>>,
    pub tx: Sender<Msg>,
    pub status: Box<dyn Fn(Status) + Send>,
}

impl Worker {
    /** Serves messages until the app quits. @param rx the message queue */
    pub fn run(self, rx: Receiver<Msg>) {
        let mut cache: Option<(String, Models)> = None;
        for msg in &rx {
            objc2::rc::autoreleasepool(|_| match msg {
                Msg::Toggle => {
                    if let Err(e) = self.dictate(&rx, &mut cache) {
                        self.show("error", e, 0.0);
                    }
                }
                Msg::Preload => {
                    let lang = self.settings.lock().unwrap().language.clone();
                    let _ = self.load(&lang, &mut cache);
                }
                _ => {}
            });
        }
    }

    fn show(&self, state: &'static str, text: impl Into<String>, level: f32) {
        (self.status)(Status { state, text: text.into(), level })
    }

    /** @param lang a language code @param cache the last loaded models @return the models for lang */
    fn load<'a>(&self, lang: &str, cache: &'a mut Option<(String, Models)>) -> Result<&'a Models, String> {
        if cache.as_ref().is_none_or(|c| c.0 != lang) {
            *cache = None;
            *cache = Some((lang.to_string(), recognizer::load(&self.dir.join("models"), lang)?));
        }
        Ok(&cache.as_ref().unwrap().1)
    }

    /** Records until the next toggle, then delivers the text. */
    fn dictate(&self, rx: &Receiver<Msg>, cache: &mut Option<(String, Models)>) -> Result<(), String> {
        let settings = self.settings.lock().unwrap().clone();
        if macos::mic_denied() {
            return Err("Allow the microphone in System Settings, Privacy".into());
        }
        if crate::models::ready(&self.dir.join("models"), &settings.language).is_none() {
            return Err("Download the language model in Settings first".into());
        }
        // The mic starts before the models load, so the first words are kept in the queue.
        let stream = audio::record(&settings.microphone, self.tx.clone())?;
        self.show("listening", "", 0.0);
        let models = self.load(&settings.language, cache)?;
        let mut session = Session::new(models, &settings.language, Default::default())?;
        let mut words: Vec<&str> =
            settings.custom_words.lines().map(str::trim).filter(|w| !w.is_empty()).collect();
        words.push(command::WAKE_WORD);
        session.set_context_phrases(&words, DEFAULT_CONTEXT_SCORE);

        let mut transcript = Transcript::default();
        for msg in rx {
            match msg {
                Msg::Audio(pcm) => {
                    let level = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
                    session.push(&pcm).into_iter().for_each(|e| transcript.apply(e));
                    self.show("listening", transcript.preview(), (level * 8.0).min(1.0));
                }
                Msg::Toggle | Msg::MicLost => break,
                Msg::Cancel => {
                    self.show("cancelled", "", 0.0);
                    return Ok(());
                }
                Msg::Preload => {}
            }
        }
        drop(stream);
        self.show("finishing", "", 0.0);
        session.finish().into_iter().for_each(|e| transcript.apply(e));
        if cancel_queued(rx, &self.tx) {
            self.show("cancelled", "", 0.0);
            return Ok(());
        }
        self.deliver(transcript.text(), &settings.language)
    }

    /** Runs, pastes, copies or discards the text and records it. @param text the transcript @param language its code */
    fn deliver(&self, text: String, language: &str) -> Result<(), String> {
        let trusted = macos::trusted(false);
        let role = if trusted { macos::focused_role() } else { None };
        let outcome = decide(&text, macos::secure_input(), trusted, role.as_deref());
        match outcome {
            Outcome::Nothing => {
                self.show("idle", "", 0.0);
                return Ok(());
            }
            Outcome::SkipSecure => {
                self.show("skipped", "Password field", 0.0);
                return Ok(());
            }
            _ => {}
        }
        let pasted = outcome == Outcome::Paste;
        let (app, title) = macos::front_app();
        let entry =
            Entry { app, title, language: language.into(), text: text.clone(), pasted, ..Default::default() };
        let saved = self.history.lock().unwrap().add(&entry).map_err(|e| format!("could not save history: {e}"));

        let pb = NSPasteboard::generalPasteboard();
        match outcome {
            Outcome::Run => {
                self.run_command(&text, trusted)?;
                saved?;
            }
            Outcome::Discard => {
                saved?;
                self.show("discarded", "No text box focused", 0.0);
            }
            Outcome::Paste => {
                let before = macos::save_clipboard(&pb);
                let ours = macos::write_clipboard(&pb, &text);
                macos::send_paste()?;
                std::thread::sleep(PASTE_WAIT);
                macos::restore_clipboard(&pb, before, ours);
                saved?;
                self.show("pasted", "", 0.0);
            }
            _ => {
                macos::write_clipboard(&pb, &text);
                saved?;
                self.show("copied", "Allow Accessibility to paste", 0.0);
            }
        }
        Ok(())
    }

    /** @param text a transcript starting with the wake word @param trusted Accessibility granted */
    fn run_command(&self, text: &str, trusted: bool) -> Result<(), String> {
        let Parsed::Run(command) = command::parse(text, &macos::installed_apps()) else {
            self.show("unknown", text, 0.0);
            return Ok(());
        };
        if !trusted && matches!(command, Command::Tab(_) | Command::NextScreen) {
            return Err("Allow Accessibility to send keys".into());
        }
        let done = match command {
            Command::OpenApp(name) => {
                macos::open(&["-a", &name])?;
                format!("Opened {name}")
            }
            Command::OpenUrl(url) => {
                macos::open(&[&url])?;
                format!("Opened {url}")
            }
            Command::Tab(n) => {
                macos::send_tab(n)?;
                if n == 9 { "Last tab".into() } else { format!("Tab {n}") }
            }
            Command::NextScreen => {
                macos::send_next_screen()?;
                "Next screen".into()
            }
        };
        self.show("done", done, 0.0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_cancels_and_other_queued_messages_are_kept() {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Msg::Toggle).unwrap();
        assert!(!cancel_queued(&rx, &tx));
        assert!(matches!(rx.try_recv(), Ok(Msg::Toggle)));
        tx.send(Msg::Cancel).unwrap();
        tx.send(Msg::Toggle).unwrap();
        assert!(cancel_queued(&rx, &tx));
        assert!(matches!(rx.try_recv(), Ok(Msg::Toggle)));
        assert!(rx.try_recv().is_err());
    }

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
}
