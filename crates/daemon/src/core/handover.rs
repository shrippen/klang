//! What a replaced klangd hands to the next: its note, made of how things stand, and taken
//! up by the first player that opens. The queue and its second are kept as always.

use std::time::Duration;

use klang_player::{Player, Rest, Sleep};

use super::Core;
use crate::note::{Note, Timer};

impl Core {
    /// The note to leave. None: no song is heard.
    pub(crate) fn note(&self) -> Option<Note> {
        let status = self.player.as_ref()?.status();
        if status.song.is_none() || status.paused {
            return None;
        }
        let sleep = match status.sleep {
            Rest::Off => Timer::Off,
            Rest::Left(seconds) => Timer::Left(seconds),
            Rest::SongEnd => Timer::SongEnd,
        };
        Some(Note {
            playing: true,
            sleep,
        })
    }

    /// The note of the klangd before, before the player opens.
    pub(crate) fn take_note(&mut self, note: Option<Note>) {
        self.handover = note;
    }
}

/// The music of the klangd before goes on, with its sleep timer.
pub(super) fn carry_on(player: &Player, note: Note) {
    if note.playing {
        player.resume();
    }
    let wish = match note.sleep {
        Timer::Off => return,
        Timer::Left(seconds) => match Duration::try_from_secs_f64(seconds) {
            Ok(left) => Sleep::After(left),
            Err(why) => return log::warn!("the note's sleep timer: {why}"),
        },
        Timer::SongEnd => Sleep::SongEnd,
    };
    player.sleep(wish);
}

#[cfg(all(test, feature = "demo"))]
mod tests;
