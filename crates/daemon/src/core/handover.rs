//! What a replaced klangd hands to the next: its note, made of how things stand, and taken
//! up by the first player that opens. The queue and its second are kept as always.

use std::time::Duration;

use klang_player::{Player, Rest, Sleep, Status};

use super::Core;
use super::on_air::heard;
use crate::note::{Note, Timer};

impl Core {
    /// The note to leave. None: no song is heard, or none would be in a moment.
    pub(crate) fn note(&self) -> Option<Note> {
        let mut note = note_of(&self.player.as_ref()?.status())?;
        note.on_air = note.on_air.map(|id| self.kept_as(id));
        Some(note)
    }

    /// The id the station `id` of the list is kept under, else `id`: by the next klangd's
    /// list `id` may be another station's.
    fn kept_as(&self, id: String) -> String {
        let (Some(library), Some(list)) = (self.library(), self.listed_now()) else {
            return id;
        };
        let kept = library.kept_stations().into_iter();
        let mut own = kept.filter(|kept| {
            let station = list.first_of([kept.id.as_str()]);
            station.is_some_and(|station| station.id == id)
        });
        own.next().map_or(id, |kept| kept.id)
    }

    /// The note of the klangd before, before the player opens.
    pub(crate) fn take_note(&mut self, note: Option<Note>) {
        self.handover = note;
    }
}

fn note_of(status: &Status) -> Option<Note> {
    // The station that waits under a mode comes back as its window leaves: unless the mode
    // is paused, or leaving brings silence.
    let waits = status.air_waits.as_ref();
    let waits = waits.filter(|_| !status.paused && !status.rests);
    let air = status.on_air.as_ref().or(waits);
    if waits.is_none() && !heard(status) {
        return None;
    }
    // A mode's scene ends with its window; after it a station, or a song of the queue that
    // waits, is heard.
    if status.scene && air.is_none() && status.queue.waits().is_none() {
        return None;
    }
    let on_air = air.map(|air| air.id.clone());
    let sleep = match status.sleep {
        // It fades out already: taken up again it would be loud once more.
        Rest::Left(seconds) if seconds <= 0.0 => return None,
        Rest::Off => Timer::Off,
        Rest::Left(seconds) => Timer::Left(seconds),
        Rest::SongEnd => Timer::SongEnd,
    };
    Some(Note {
        playing: true,
        sleep,
        on_air,
    })
}

/// The music of the klangd before goes on, with its sleep timer. An internet radio is
/// tuned in anew instead (`tune_in_again`): the queue under it stays waiting.
pub(super) fn carry_on(player: &Player, note: &Note) {
    if note.playing && note.on_air.is_none() {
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
