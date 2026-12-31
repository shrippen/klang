//! What the core is told of how to play: the settings it decides by, what a pause is worth.

use klang_smartmix::Style;

use super::{Core, Tempo, Want};
use crate::settings::{Dj, DjMode, Loudness};

/// What a pause is worth when a song is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// The song waits in it.
    Keep,
    /// The song ends it as it comes in.
    End,
}

/// How the player sounds: values from the settings the decisions need.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Tuning {
    pub(crate) loudness: Loudness,
    pub(crate) crossfade_s: f64,
    /// Modes bring an ambience of their own.
    pub(crate) ambience: bool,
    /// How often the DJ brings a guest.
    pub(crate) dj: Dj,
    /// Which one.
    pub(crate) dj_mode: DjMode,
    /// The settings offer another tempo.
    pub(crate) tempo_button: bool,
    /// A skip waits for the next bar and mixes in this style: smart mix is on.
    pub(crate) skip: Option<Style>,
}

impl Core {
    /// New settings: what sounds is leveled anew; the rest is used as it comes.
    pub(super) fn tune(&mut self, tuning: Tuning) {
        let leveled = tuning.loudness != self.tuning.loudness;
        let was = self.tuning.dj_mode;
        let booked = tuning.dj != self.tuning.dj || tuning.dj_mode != was;
        self.tuning = tuning;
        // Smart mix off: no skip waits for a bar any more.
        if tuning.skip.is_none() {
            self.call_off();
        }
        if booked {
            self.booth_changed(was);
        }
        if !tuning.tempo_button {
            self.tempo = Tempo::NORMAL;
        }
        if !tuning.ambience
            && self.ambient().is_some()
            && let Want::Scene { fade_s, .. } = self.want
        {
            self.give_way(fade_s);
        }
        if leveled {
            self.relevel();
        }
    }
}
