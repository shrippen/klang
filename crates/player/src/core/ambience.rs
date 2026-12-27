//! A mode's ambience: a scene of one looping part whose track is a generated sound. It is
//! no song: never heard, told or shown as one. The queue waits under it as under any scene.
//!
//! ```text
//!  queue plays ──ambience──▶ waits ──toQueue──▶ plays on
//!  queue paused ─ambience──▶ engine runs ─toQueue──▶ paused again
//!  queue silent ─ambience──▶ waits ──toQueue──▶ still silent
//! ```

use klang_dsp::{Place, Strip};
use klang_engine::Ending;
use klang_navidrome::Song;

use super::{Core, Home, Owed, Pause, Want};
use crate::Part;

/// Marks the made-up song that carries a mode's sound: `ambience:<mode>`.
const PREFIX: &str = "ambience:";

/// How the music was when the first mode came over it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Before {
    Playing,
    Paused,
    /// Nothing played: leaving does not start it.
    Silent,
}

fn song(mode: &str) -> Song {
    Song {
        id: format!("{PREFIX}{mode}"),
        title: mode.to_string(),
        ..Song::default()
    }
}

/// How long the music takes to come back when the person asks for it.
pub(super) const BACK_S: f32 = 1.5;

/// The mode whose ambience `song` carries; none for a real song.
pub(crate) fn mode_of(song: &Song) -> Option<&str> {
    song.id.strip_prefix(PREFIX)
}

/// Whether a source or song id is an ambience's.
pub(super) fn is_ambience(id: &str) -> bool {
    id.starts_with(PREFIX)
}

impl Core {
    /// The mode's sound is wanted from now on; it comes once its file is there.
    pub(super) fn ambience(&mut self, mode: &str, fade_s: f32) {
        if !self.tuning.ambience {
            return;
        }
        let song = song(mode);
        self.wakes = true;
        // It failed before: tried again.
        self.fetches.forgive(&song.id);
        let part = Part {
            song,
            gain: 1.0,
            start_s: 0.0,
            ending: Ending::Loop,
            place: Place::Flat,
            strip: Strip::default(),
        };
        self.sing(vec![part], fade_s);
    }

    /// The mode whose ambience is wanted.
    pub(crate) fn ambient(&self) -> Option<&str> {
        match &self.want {
            Want::Scene { parts, .. } => parts.first().and_then(|part| mode_of(&part.song)),
            _ => None,
        }
    }

    /// How the music is now, for the mode that opens. What was asked for and has not come yet
    /// is `owed`.
    pub(super) fn music(&self) -> Before {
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
    pub(super) fn no_ambience(&mut self, song: &Song, why: &str) {
        log::warn!("{}: {why}", song.id);
        self.fetches.failed(&song.id);
        if self.ambient() == mode_of(song)
            && let Want::Scene { fade_s, .. } = self.want
        {
            self.give_way(fade_s);
        }
    }
}
