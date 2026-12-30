//! Detects a tap of the right Option key: pressed and released with nothing in between.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /** Right Option went down. alone: no other modifier was held. */
    Down { alone: bool },
    Up,
    /** Any other key, modifier or mouse button. */
    Other,
}

#[derive(Default)]
pub struct TapDetector {
    armed: bool,
}

impl TapDetector {
    /** @param key the next input event @return true when a tap completes */
    pub fn feed(&mut self, key: Key) -> bool {
        match key {
            Key::Down { alone } => self.armed = alone,
            Key::Other => self.armed = false,
            Key::Up => return std::mem::take(&mut self.armed),
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taps(keys: &[Key]) -> usize {
        let mut d = TapDetector::default();
        keys.iter().filter(|k| d.feed(**k)).count()
    }

    #[test]
    fn a_lone_press_and_release_is_a_tap() {
        assert_eq!(taps(&[Key::Down { alone: true }, Key::Up]), 1);
    }

    #[test]
    fn typing_a_special_character_is_not() {
        assert_eq!(taps(&[Key::Down { alone: true }, Key::Other, Key::Up]), 0);
    }

    #[test]
    fn neither_is_a_combination_or_a_stray_release() {
        assert_eq!(taps(&[Key::Down { alone: false }, Key::Up]), 0);
        assert_eq!(taps(&[Key::Up]), 0);
    }
}
