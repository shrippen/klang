//! A mode's ambience: a scene of one looping part whose track is a generated sound
//! (`Piece::Ambience`, no song). The queue waits under it as under any scene.
//!
//! ```text
//!  queue plays ──ambience──▶ waits ──toQueue──▶ plays on
//!  queue paused ─ambience──▶ engine runs ─toQueue──▶ paused again
//!  queue silent ─ambience──▶ waits ──toQueue──▶ still silent
//! ```

use super::{Core, Home, Owed, Pause, Piece, ScenePart, Want};
use crate::Event;

/// How the music was when the first mode came over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Before {
    Playing,
    Paused,
    /// Nothing played: leaving does not start it.
    Silent,
}

/// How long the music takes to come back when the person asks for it.
pub(super) const BACK_S: f32 = 1.5;

impl Core {
    /// The mode's sound is wanted from now on; it comes once its file is there.
    pub(super) fn ambience(&mut self, mode: &str, fade_s: f32) {
        if !self.tuning.ambience {
            return;
        }
        let part = ScenePart::ambience(mode);
        self.wakes = true;
        // It failed before: tried again.
        self.fetches.forgive(part.piece.id());
        self.sing(vec![part], fade_s);
    }

    /// The mode whose ambience is wanted.
    pub(crate) fn ambient(&self) -> Option<&str> {
        match &self.want {
            Want::Scene { parts, .. } => parts.first().and_then(|part| part.piece.mode()),
            _ => None,
        }
    }

    /// How the music is now, for the mode that opens. What was asked for and has not come yet
    /// is `owed`.
    pub(super) fn music(&self) -> Before {
        if matches!(self.want, Want::Live) {
            return self.air_music();
        }
        let silent =
            self.lead.is_none() && !self.parts_sound() && matches!(self.owed, Owed::Nothing);

        match (silent, self.paused) {
            (true, _) => Before::Silent,
            (false, true) => Before::Paused,
            (false, false) => Before::Playing,
        }
    }

    /// The ambience is about to sound, a pause or not. One it ends counts as made before the
    /// mode: the music under it is held. What was silent stays silent.
    pub(super) fn dip(&mut self) {
        // Once: a pause made since is the person's.
        if std::mem::take(&mut self.wakes) && self.paused {
            self.resume = true;
            // A song asked for since is held by the pause, silence before or not.
            if self.before != Some(Before::Silent) || !matches!(self.owed, Owed::Nothing) {
                self.before = Some(Before::Paused);
            }
        }
    }

    /// Leaving the mode would bring no music: `homeward` has none, or music that was paused
    /// before the mode. A pause made in the mode is no such: its song comes back held.
    pub(crate) fn rests(&self) -> bool {
        if !matches!(self.want, Want::Scene { .. }) {
            return false;
        }
        if let Some(rests) = self.air_rests() {
            return rests;
        }
        let held = self.before == Some(Before::Paused);

        match (self.homeward(), self.owed) {
            // The chooser is asked: its song comes.
            (Home::Comes { pause, .. }, _) | (Home::Stays, Owed::Next(pause)) => {
                held && pause == Pause::Keep
            }
            (Home::Stays, _) => held || self.lead.is_none(),
        }
    }

    /// The mode has no sound, or it cannot be made: as if the mode were left.
    pub(super) fn no_ambience(&mut self, piece: &Piece, why: &str) {
        log::warn!("{}: {why}", piece.id());
        let anew = self.fetches.again(piece.id());
        self.fetches.failed(piece.id());
        if self.ambient() != piece.mode() {
            return;
        }
        let Want::Scene { fade_s, .. } = self.want else {
            return;
        };

        // It sounded and broke: say why it goes. A first render that fails stays in the log.
        if anew && let Some(mode) = piece.mode() {
            self.emit(Event::Trouble(format!("{mode}: {why}")));
        }
        self.give_way(fade_s);
    }
}
