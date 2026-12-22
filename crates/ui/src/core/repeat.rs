//! Shuffle and repeat, as QML asks for them: the word in, the player's edit out.

use std::time::{SystemTime, UNIX_EPOCH};

use klang_player::{Edit, Repeat};

use super::Core;

/// QML's words: "one", "all"; anything else is off.
fn mode(word: &str) -> Repeat {
    match word {
        "one" => Repeat::One,
        "all" => Repeat::All,
        _ => Repeat::Off,
    }
}

/// The clock makes the seed: the player's core takes no randomness of its own.
fn seed() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_nanos() as u64)
}

impl Core {
    pub(crate) fn shuffle(&self) {
        self.edit(Edit::Shuffle { seed: seed() });
    }

    pub(crate) fn repeat(&self, word: &str) {
        self.edit(Edit::Repeat(mode(word)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_make_the_mode() {
        assert_eq!(mode("one"), Repeat::One);
        assert_eq!(mode("all"), Repeat::All);
        assert_eq!(mode("off"), Repeat::Off);
        assert_eq!(mode("x"), Repeat::Off);
    }
}
