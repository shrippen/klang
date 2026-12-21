//! The sleep timer, as QML asks for it: a word and minutes in, the player's `Sleep` out.

use std::time::Duration;

use klang_player::Sleep;

use super::Core;

const SECS_PER_MINUTE: f64 = 60.0;

/// QML's words: "after" (with minutes), "song" (at the song's end); anything else is off.
fn wish(kind: &str, minutes: f64) -> Sleep {
    match kind {
        "after" if minutes > 0.0 => {
            Sleep::After(Duration::from_secs_f64(minutes * SECS_PER_MINUTE))
        }
        "song" => Sleep::SongEnd,
        _ => Sleep::Off,
    }
}

impl Core {
    pub(crate) fn sleep(&self, kind: &str, minutes: f64) {
        self.with_player(|player| player.sleep(wish(kind, minutes)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_make_the_timer() {
        assert_eq!(wish("after", 15.0), Sleep::After(Duration::from_secs(900)));
        assert_eq!(wish("song", 0.0), Sleep::SongEnd);
        assert_eq!(wish("off", 30.0), Sleep::Off);
        assert_eq!(wish("after", 0.0), Sleep::Off);
    }
}
