//! Reads and writes the preferences file.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const RIGHT_OPTION: &str = "RightOption";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    /** RIGHT_OPTION or a shortcut such as Command+Shift+Space. */
    pub hotkey: String,
    /** Input device name; empty for the system default. */
    pub microphone: String,
    /** One word or phrase per line. */
    pub custom_words: String,
    pub icon_position: Option<(i32, i32)>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: "en".into(),
            hotkey: RIGHT_OPTION.into(),
            microphone: String::new(),
            custom_words: String::new(),
            icon_position: None,
        }
    }
}

impl Settings {
    /** @param dir the app data folder @return saved settings, or the defaults */
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /** @param dir the app data folder */
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::write(dir.join("settings.json"), serde_json::to_vec_pretty(self)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_survives_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("TinyDictate-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
        let s = Settings { language: "de".into(), ..Default::default() };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        std::fs::write(dir.join("settings.json"), "{not json").unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());
    }
}
