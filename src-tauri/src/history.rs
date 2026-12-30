//! Stores what was dictated, when, and where it went.

use rusqlite::{Connection, params};
use serde::Serialize;
use std::path::Path;

/** Rows older than this are cleared, as an SQLite date offset. */
const KEEP: &str = "-30 days";
/** Most rows one listing returns. */
const LIMIT: i64 = 500;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Entry {
    pub id: i64,
    /** UTC, as YYYY-MM-DDTHH:MM:SSZ. */
    pub time: String,
    pub app: String,
    pub title: String,
    pub language: String,
    pub text: String,
    pub pasted: bool,
}

pub struct History(Connection);

impl History {
    /** @param path the database file @return the history, created if missing */
    pub fn open(path: &Path) -> rusqlite::Result<History> {
        let c = Connection::open(path)?;
        c.execute_batch(
            "PRAGMA secure_delete = ON;
            CREATE TABLE IF NOT EXISTS entry (
                id INTEGER PRIMARY KEY,
                time TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
                app TEXT NOT NULL, title TEXT NOT NULL, language TEXT NOT NULL,
                text TEXT NOT NULL, pasted INTEGER NOT NULL)",
        )?;
        let history = History(c);
        history.expire();
        Ok(history)
    }

    /** Clears rows past their age. A failure is logged and does not stop the caller. */
    pub fn expire(&self) {
        let sql = "DELETE FROM entry WHERE time < strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1)";
        if let Err(e) = self.0.execute(sql, [KEEP]) {
            eprintln!("could not clear old history: {e}");
        }
    }

    /** @param e the row to add; id and time are set by the database */
    pub fn add(&self, e: &Entry) -> rusqlite::Result<()> {
        self.expire();
        self.0.execute(
            "INSERT INTO entry (app, title, language, text, pasted) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.app, e.title, e.language, e.text, e.pasted],
        )?;
        Ok(())
    }

    /** @param query text to find in the dictation, app or title; empty for all @return newest first */
    pub fn list(&self, query: &str) -> rusqlite::Result<Vec<Entry>> {
        self.expire();
        let mut s = self.0.prepare(
            "SELECT id, time, app, title, language, text, pasted FROM entry
             WHERE ?1 = '' OR instr(lower(text), lower(?1)) OR instr(lower(app), lower(?1))
                OR instr(lower(title), lower(?1))
             ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = s.query_map(params![query, LIMIT], |r| {
            Ok(Entry {
                id: r.get(0)?,
                time: r.get(1)?,
                app: r.get(2)?,
                title: r.get(3)?,
                language: r.get(4)?,
                text: r.get(5)?,
                pasted: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    /** @param id the row to remove */
    pub fn delete(&self, id: i64) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM entry WHERE id = ?1", [id]).map(drop)
    }

    /** Removes every row. */
    pub fn clear(&self) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM entry", []).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(app: &str, text: &str) -> Entry {
        Entry { app: app.into(), text: text.into(), language: "en".into(), pasted: true, ..Default::default() }
    }

    #[test]
    fn adds_lists_newest_first_and_deletes() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.add(&entry("Slack", "first")).unwrap();
        h.add(&entry("Mail", "second")).unwrap();
        let all = h.list("").unwrap();
        assert_eq!((all[0].text.as_str(), all.len()), ("second", 2));
        assert!(all[0].time.ends_with('Z'));
        assert_eq!(h.list("slack").unwrap()[0].text, "first");
        h.delete(all[0].id).unwrap();
        assert_eq!(h.list("").unwrap().len(), 1);
        h.clear().unwrap();
        assert!(h.list("").unwrap().is_empty());
    }

    #[test]
    fn rows_older_than_30_days_are_cleared() {
        let h = History::open(Path::new(":memory:")).unwrap();
        for age in ["-31 days", "-29 days"] {
            h.0.execute(
                "INSERT INTO entry (time, app, title, language, text, pasted)
                 VALUES (strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1), 'A', '', 'en', ?1, 1)",
                [age],
            )
            .unwrap();
        }
        let left = h.list("").unwrap();
        assert_eq!((left.len(), left[0].text.as_str()), (1, "-29 days"));
    }

    #[test]
    fn a_failed_cleanup_does_not_block_adding_or_listing() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.0.execute_batch(
            "INSERT INTO entry (time, app, title, language, text, pasted) VALUES ('2000-01-01T00:00:00Z', 'A', '', 'en', 'old', 1);
             CREATE TRIGGER stuck BEFORE DELETE ON entry BEGIN SELECT RAISE(ABORT, 'stuck'); END;",
        )
        .unwrap();
        h.add(&entry("A", "new")).unwrap();
        assert_eq!(h.list("").unwrap().len(), 2);
    }

    #[test]
    fn wildcard_characters_match_literally() {
        let h = History::open(Path::new(":memory:")).unwrap();
        h.add(&entry("A", "100% sure")).unwrap();
        h.add(&entry("A", "plain")).unwrap();
        assert_eq!(h.list("%").unwrap().len(), 1);
        assert_eq!(h.list("_").unwrap().len(), 0);
    }
}
