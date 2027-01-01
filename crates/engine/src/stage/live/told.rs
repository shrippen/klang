//! What a source tells of the way its file takes into the mix.

use klang_dsp::{Place, WayBack};

use super::{Live, since};
use crate::Signal;

impl Live {
    /// Whether a stretcher plays it at another tempo: for a plan or on its way back.
    pub(in crate::stage) fn retimed(&self, clock: u64, rate: u32) -> bool {
        let curved = self
            .running(clock, rate)
            .any(|(at, _, t)| t < self.runs[at].stretched_s);
        self.bent.is_some() && (curved || self.under_way(self.source.way_back, clock, rate))
    }

    /// Whether a stretcher plays it moved in pitch.
    pub(in crate::stage) fn pitched(&self, clock: u64, rate: u32) -> bool {
        self.bent.is_some() && self.under_way(self.source.pitch_back, clock, rate)
    }

    /// Whether `way` is not yet over.
    fn under_way(&self, way: Option<WayBack>, clock: u64, rate: u32) -> bool {
        let since = self.began.map(|began| since(began, clock, rate));
        way.zip(since).is_some_and(|(way, t)| t < way.end_s())
    }

    /// What becomes of its file on the way into the mix, at frame `clock`; none while
    /// virtual or its format is unknown.
    pub(in crate::stage) fn signal(&self, clock: u64, rate: u32) -> Option<Signal> {
        let deck = self.deck.as_ref().filter(|_| !self.catching_up)?;
        let ramped = self.running(clock, rate).next().is_some();
        Some(Signal {
            file: deck.format()?,
            rate: deck.rate(),
            between: deck.between(),
            level: self.heard(clock, rate),
            correction: self.correction,
            joined: ramped || self.strip.is_some() || self.source.place != Place::Flat,
            room: false,
            stretched: self.retimed(clock, rate),
            pitched: self.pitched(clock, rate),
            limited: false,
        })
    }
}
