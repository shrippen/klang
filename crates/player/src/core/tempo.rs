//! The tempo of the queue's songs, at the same pitch. It is the person's until they set it
//! back, and is not kept over a restart. Off in the settings, under a mode and on the
//! radio it is normal.

use std::time::Instant;

use super::{Core, Effect, Input, Want};

/// A tempo in percent of the song's own, in steps the controls offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tempo(u16);

impl Tempo {
    pub const NORMAL: Tempo = Tempo(100);
    pub const MIN: u16 = 50;
    pub const MAX: u16 = 200;
    pub const STEP: u16 = 5;
    const PERCENT: f64 = 100.0;

    /// The nearest step between `MIN` and `MAX`.
    pub fn of(percent: u16) -> Tempo {
        let within = percent.clamp(Tempo::MIN, Tempo::MAX);
        Tempo((within + Tempo::STEP / 2) / Tempo::STEP * Tempo::STEP)
    }

    /// The nearest step to `ratio`, 1.0 the song's own.
    pub fn of_ratio(ratio: f64) -> Tempo {
        // `as` saturates, and takes NaN for 0: the slowest.
        Tempo::of((ratio * Tempo::PERCENT).round() as u16)
    }

    pub fn percent(self) -> u16 {
        self.0
    }

    pub fn ratio(self) -> f64 {
        f64::from(self.0) / Tempo::PERCENT
    }
}

impl Core {
    /// What the person says of how the music plays: the sleep timer, the tempo.
    pub(super) fn how_it_plays(&mut self, wish: Input, now: Instant) {
        match wish {
            Input::Sleep(wish) => self.set_sleep(wish, now),
            Input::Tempo(tempo) => self.set_tempo(tempo),
            _ => {}
        }
    }

    fn set_tempo(&mut self, tempo: Tempo) {
        if self.changeable() {
            self.tempo = tempo;
        }
    }

    /// The tempo the person may change now; none where it is normal whatever they want.
    pub(crate) fn tempo(&self) -> Option<Tempo> {
        self.changeable().then_some(self.tempo)
    }

    fn changeable(&self) -> bool {
        self.tuning.tempo_button && matches!(self.want, Want::Nothing | Want::Single(_))
    }

    /// Tells the engine where the tempo that counts has changed.
    pub(super) fn settle_tempo(&mut self) {
        let now = self.tempo().unwrap_or(Tempo::NORMAL);
        if std::mem::replace(&mut self.sent, now) != now {
            self.effects.push(Effect::Tempo(now));
        }
    }
}
