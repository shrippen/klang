//! Shuffle and repeat, as QML asks for them: the choice in, the player's edit out.

use std::time::{SystemTime, UNIX_EPOCH};

use klang_player::{Edit, Repeat};
use klang_wire as wire;

use super::Core;

/// The wire's choice as the player's.
fn mode(wanted: wire::Repeat) -> Repeat {
    match wanted {
        wire::Repeat::Off => Repeat::Off,
        wire::Repeat::One => Repeat::One,
        wire::Repeat::All => Repeat::All,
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

    pub(crate) fn repeat(&self, wanted: wire::Repeat) {
        self.edit(Edit::Repeat(mode(wanted)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_make_the_mode() {
        assert_eq!(mode(wire::Repeat::One), Repeat::One);
        assert_eq!(mode(wire::Repeat::All), Repeat::All);
        assert_eq!(mode(wire::Repeat::Off), Repeat::Off);
    }
}
