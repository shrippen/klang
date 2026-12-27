//! Whether a source whose turn has come begins at the card's rate, or waits for the card
//! to take its file's. Only from silence: never while anything else sounds.
//!
//! ```text
//!  due ─▶ alone? ─▶ rate known? ─▶ another, offered? ─▶ old one gone? ─▶ deck ready?
//!          no│         late│            no│              long fade│          │
//!            └─────────────┴──── begin ───┴───────────────────────┘          ▼
//!                                                              wish: the output changes,
//!                                                              then it begins at frame 0
//! ```

use super::live::State;
use super::{Stage, anchor, glide};
use crate::rates::Offered;
use crate::scene::Ending;

/// A source is held this long for its file's rate or first frames, then begins as it is.
const RATE_WAIT_S: f64 = 2.0;
/// A source fading out over at most this is waited for; over longer the new one is
/// converted.
const LONGEST_FADE_S: f32 = 0.5;

/// A source that waits though its turn has come.
#[derive(Debug, Clone, Copy)]
pub(super) struct Held {
    /// The frame its turn came.
    pub(super) since: u64,
    /// The rate the output should change to now.
    wish: Option<u32>,
}

/// What becomes of a due source.
enum Verdict {
    Begin,
    Hold { wish: Option<u32> },
}

impl Stage {
    /// The rates the card can follow songs with; none: the rate stays. A wish made of the
    /// ones before is off: what waits is judged anew. Refused rates stay refused.
    pub(crate) fn follow(&mut self, offered: Offered) {
        self.offered = offered.refusing_as(&self.offered);
        for held in self.lives.iter_mut().filter_map(|live| live.held.as_mut()) {
            held.wish = None;
        }
    }

    /// The output is asked for anew: every rate may be tried again.
    pub(crate) fn forget_refused(&mut self) {
        self.offered.forget_refused();
    }

    #[cfg(test)]
    pub(crate) fn offers(&self, rate: u32) -> bool {
        self.offered.has(rate)
    }

    pub(crate) fn refuse(&mut self, rate: u32) {
        self.offered.refuse(rate);
    }

    /// The rate the output should change to, so that a held source can begin.
    pub(crate) fn wish(&self) -> Option<u32> {
        self.lives
            .iter()
            .filter(|live| live.state == State::Waiting)
            .find_map(|live| live.held.and_then(|held| held.wish))
    }

    /// Whether the due source `index` begins now; else it is held.
    pub(super) fn admit(&mut self, index: usize) -> bool {
        let verdict = self.judge(index);
        let (clock, opener) = (self.clock, self.opener);
        let live = &mut self.lives[index];
        match verdict {
            Verdict::Begin => {
                if live.held.take().is_some() {
                    live.unprepare(opener);
                }
                true
            }
            Verdict::Hold { wish } => {
                let since = live.held.map_or(clock, |held| held.since);
                live.held = Some(Held { since, wish });
                false
            }
        }
    }

    fn judge(&mut self, index: usize) -> Verdict {
        if !self.offered.any() {
            return Verdict::Begin;
        }
        let live = &self.lives[index];
        let plain = live.source.ending == Ending::Once && live.source.ramps.is_empty();
        if !plain || live.failure().is_some() || self.has_company(index) {
            return Verdict::Begin;
        }

        let (clock, opener) = (self.clock, self.opener);
        let fades = self.fades(index);
        let live = &mut self.lives[index];
        let since = live.held.map_or(clock, |held| held.since);
        // A stream is silent until it has connected: its rate is waited for.
        let late = live.source.track.stream.is_none()
            && (clock - since) as f64 >= RATE_WAIT_S * f64::from(opener.rate);
        let waits = match late {
            true => Verdict::Begin,
            false => Verdict::Hold { wish: None },
        };
        if over_unheard(live) {
            return Verdict::Begin;
        }
        let Some(rate) = live.file_rate() else {
            return waits;
        };
        if rate == opener.rate || !self.offered.has(rate) || fades == Fades::Long {
            return Verdict::Begin;
        }

        // Decodes while the old one fades, so the pause is no longer than the change.
        live.prepare(opener, rate);
        if fades == Fades::Short {
            return Verdict::Hold { wish: None };
        }
        if !live.ready() {
            return waits;
        }
        Verdict::Hold { wish: Some(rate) }
    }

    /// Whether anything else sounds or is about to, fading ones aside.
    fn has_company(&self, index: usize) -> bool {
        self.lives.iter().enumerate().any(|(other, live)| {
            let sounds = match live.state {
                State::Sounding => live.ended_at.is_none(),
                // One that follows this source comes after it.
                State::Waiting => {
                    anchor(&live.source.begin) != Some(self.lives[index].source.id.as_str())
                        && self.until(&live.source.begin) == Some(0)
                }
                State::Leaving => false,
            };
            other != index && sounds
        })
    }

    /// What still fades out besides source `index`.
    fn fades(&self, index: usize) -> Fades {
        let shortest = glide(LONGEST_FADE_S, self.opener.rate);
        let leaving = self
            .lives
            .iter()
            .enumerate()
            .filter(|(other, live)| *other != index && live.state == State::Leaving);
        let mut fades = Fades::None;
        for (_, live) in leaving {
            if live.glide < shortest {
                return Fades::Long;
            }
            fades = Fades::Short;
        }
        fades
    }

    /// A seek while nothing sounds yet moves where the held source begins.
    pub(super) fn seek_held(&mut self, seconds: f64) {
        let opener = self.opener;
        let held =
            |live: &&mut super::Live| live.held.is_some() && live.source.track.stream.is_none();
        if let Some(live) = self.lives.iter_mut().find(held) {
            live.reopen(opener, seconds);
        }
    }
}

/// Whether a held stream is over without a sound, so nothing is left to wait for. Asks it
/// for frames: an inline deck opens its stream only then.
fn over_unheard(live: &mut super::Live) -> bool {
    if live.source.track.stream.is_none() {
        return false;
    }
    live.ready();
    live.drained()
}

#[derive(PartialEq)]
enum Fades {
    None,
    Short,
    Long,
}
