//! The card changes its rate between two songs, on the render thread. It never waits:
//! commands are obeyed meanwhile and may call it off.
//!
//! ```text
//!  wish ─▶ render no more ─▶ ring empty ─▶ latency and a period past ─▶ close, open at rate
//!                                                     ✗─▶ open at the old rate
//!                                                             ✗─▶ DeviceLost
//! ```

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::Render;
use crate::output::{Lingering, Output, Wanted};
use crate::pace::Pace;
use crate::rates::Offered;
use crate::reserve::Reserved;
use crate::{Error, Event, Loss, Rates};

/// A card that does not take what is left within this changes anyway.
const DRAIN_LIMIT: Duration = Duration::from_secs(1);

/// The card playing out.
#[derive(Debug, Clone, Copy)]
pub(super) struct Drain {
    since: Instant,
    /// The moment the ring ran empty.
    empty: Option<Instant>,
}

/// Whether there may be more for the card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Card {
    Takes,
    PlaysOut,
}

/// The rates `out` follows songs with: a card alone, and only if asked to.
pub(super) fn follows(out: &Output, wanted: &Wanted) -> Offered {
    match wanted.rates {
        Rates::Follow => out.offered.clone(),
        Rates::Fixed => Offered::default(),
    }
}

impl Render {
    /// `wanted` asking for the rate the card runs at, if it follows songs: opening it
    /// anew does not change the rate mid-song.
    pub(super) fn keeping_rate(&self, wanted: Wanted) -> Wanted {
        let follows = wanted.rates == Rates::Follow && self.out.offered.any();
        Wanted {
            rate: follows.then_some(self.out.rate),
            ..wanted
        }
    }

    /// One step towards the rate the mixer wishes for, if it does.
    pub(super) fn tune(
        &mut self,
        now: Instant,
        open: impl FnMut(&Wanted, Option<Reserved>, &mut Lingering) -> Result<Output, Error>,
    ) -> Card {
        let Some(rate) = self.mixer.wish() else {
            self.drain = None;
            return Card::Takes;
        };
        // Nothing to change: what waits begins as if the card did not follow.
        if self.out.opened().is_none() {
            self.drain = None;
            self.mixer.follow(Offered::default());
            return Card::Takes;
        }

        let left = self.ahead_frames();
        let drain = self.drain.get_or_insert(Drain {
            since: now,
            empty: None,
        });
        drain.empty = match left {
            0 => drain.empty.or(Some(now)),
            _ => None,
        };
        // The latency is of the last callback's first frame: its period plays after that.
        let micros = |of: &AtomicU64| Duration::from_micros(of.load(Ordering::Relaxed));
        let tail = micros(&self.out.latency_us) + micros(&self.out.period_us);
        let played = drain.empty.is_some_and(|empty| now >= empty + tail);
        if !played && now < drain.since + DRAIN_LIMIT {
            return Card::PlaysOut;
        }

        self.drain = None;
        self.change_rate(rate, open);
        Card::Takes
    }

    /// Closes the card and opens it at `rate`, its reservation kept; at the old rate if
    /// that fails.
    fn change_rate(
        &mut self,
        rate: u32,
        mut open: impl FnMut(&Wanted, Option<Reserved>, &mut Lingering) -> Result<Output, Error>,
    ) {
        let kept = self.out.close();
        let asked = Wanted {
            rate: Some(rate),
            ..self.wanted.clone()
        };
        let error = match open(&asked, kept, &mut self.lingering) {
            Ok(out) => {
                // A card may give another rate than asked: not to be asked again.
                let missed = out.rate != rate;
                self.wanted = asked;
                self.play_retuned(out);
                if missed {
                    self.mixer.refuse(rate);
                }
                return;
            }
            Err(error) => error,
        };
        log::warn!("{error}");

        let before = Wanted {
            rate: Some(self.out.rate),
            ..self.wanted.clone()
        };
        match open(&before, None, &mut self.lingering) {
            Ok(out) => {
                self.play_retuned(out);
                self.mixer.refuse(rate);
            }
            Err(error) => {
                self.mixer.follow(Offered::default());
                let _ = self.wires.events.send(Event::DeviceLost {
                    why: error.to_string(),
                    cause: Loss::Gone,
                });
            }
        }
    }

    /// Through `out`, from silence: unlike [`Render::play_on`] without a fade.
    fn play_retuned(&mut self, out: Output) {
        self.mixer.follow(follows(&out, &self.wanted));
        self.mixer.retune(out.rate, out.layout);
        self.pace = Pace::new(out.rate, super::AHEAD_S, Instant::now());
        self.heard.clear();
        // Its ring is empty by this change: the speaker did not run dry.
        self.lead.rest();
        self.out = out;
    }
}

#[cfg(test)]
mod tests;
