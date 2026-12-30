//! Turns recognizer events into the text to paste.

use tinyasr::{Event, Word};

#[derive(Default)]
pub struct Transcript {
    committed: Vec<Word>,
    pending: Vec<Word>,
}

impl Transcript {
    /** Folds one recognizer event into the transcript. @param e the event */
    pub fn apply(&mut self, e: Event) {
        match e {
            Event::Commit(words) => {
                self.committed.extend(words);
                self.pending.clear();
            }
            Event::Replace(words) => {
                self.committed = words;
                self.pending.clear();
            }
            Event::Partial { open, tail } => self.pending = open.into_iter().chain(tail).collect(),
            _ => {}
        }
    }

    /** @return the final text */
    pub fn text(&self) -> String {
        join(self.committed.iter())
    }

    /** @return the final text followed by the words that may still change */
    pub fn preview(&self) -> String {
        join(self.committed.iter().chain(&self.pending))
    }
}

/** @param words words in order @return them as one string */
fn join<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    let mut out = String::new();
    for w in words {
        let newline = w.text.starts_with('\n');
        if !(out.is_empty() || newline || w.join || out.ends_with('\n')) {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, join: bool) -> Word {
        Word { text: text.into(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn commits_append_and_partial_only_previews() {
        let mut t = Transcript::default();
        t.apply(Event::Commit(vec![w("Hello,", false)]));
        t.apply(Event::Partial { open: vec![w("wor", false)], tail: vec![] });
        assert_eq!(t.text(), "Hello,");
        assert_eq!(t.preview(), "Hello, wor");
        t.apply(Event::Commit(vec![w("world.", false)]));
        assert_eq!(t.preview(), "Hello, world.");
    }

    #[test]
    fn replace_overrides_and_newlines_and_joins_take_no_space() {
        let mut t = Transcript::default();
        t.apply(Event::Commit(vec![w("old", false)]));
        t.apply(Event::Replace(vec![w("One.", false), w("\n\n", false), w("Two", false), w("三", true)]));
        assert_eq!(t.text(), "One.\n\nTwo三");
    }

    #[test]
    fn nothing_heard_is_empty() {
        assert_eq!(Transcript::default().text(), "");
    }
}
