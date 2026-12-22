//! The sleep timer, as QML asks for it: a kind and minutes in, the player's `Sleep` out.

use std::time::Duration;

use klang_player::Sleep;
use klang_wire::SleepKind;

use super::Core;

const SECS_PER_MINUTE: f64 = 60.0;

/// "after" without minutes is off.
fn wish(kind: SleepKind, minutes: f64) -> Sleep {
    match kind {
        SleepKind::After if minutes > 0.0 => {
            Sleep::After(Duration::from_secs_f64(minutes * SECS_PER_MINUTE))
        }
        SleepKind::Song => Sleep::SongEnd,
        SleepKind::After | SleepKind::Off => Sleep::Off,
    }
}

impl Core {
    pub(crate) fn sleep(&self, kind: SleepKind, minutes: f64) {
        self.with_player(|player| player.sleep(wish(kind, minutes)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kinds_make_the_timer() {
        let quarter = Sleep::After(Duration::from_secs(900));
        assert_eq!(wish(SleepKind::After, 15.0), quarter);
        assert_eq!(wish(SleepKind::Song, 0.0), Sleep::SongEnd);
        assert_eq!(wish(SleepKind::Off, 30.0), Sleep::Off);
        assert_eq!(wish(SleepKind::After, 0.0), Sleep::Off);
    }
}
