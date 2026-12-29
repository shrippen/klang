//! How far ahead of the speaker to render. Usually plenty; while a head is followed as little
//! as holds, since a turn is heard only after what is rendered already. What holds is learnt:
//! each time the speaker runs dry (a computer at its limit), the lead grows.

use std::time::{Duration, Instant};

/// Rendered audio kept ahead of the speaker. More is safer, less reacts faster.
pub(super) const AHEAD_S: f64 = 0.12;
/// While a head is followed: this much more than the device takes at once, for a thread that
/// wakes late.
const SPARE_S: f64 = 0.015;
/// What it grows by when the speaker ran dry.
const MORE_S: f64 = 0.02;
/// How long it must have held to be tried shorter again.
const CALM: Duration = Duration::from_secs(600);

pub(super) struct Lead {
    spare_s: f64,
    /// The block before this one went to a speaker that plays.
    flows: bool,
    /// When `spare_s` last changed.
    changed: Instant,
}

impl Lead {
    pub(super) fn new(now: Instant) -> Lead {
        Lead {
            spare_s: SPARE_S,
            flows: false,
            changed: now,
        }
    }

    /// The seconds to render ahead for a device that takes `period_us` at once (0: not known
    /// yet); `hurried` while a head is followed.
    pub(super) fn seconds(&self, hurried: bool, period_us: u64) -> f64 {
        if !hurried || period_us == 0 {
            return AHEAD_S;
        }
        let period_s = Duration::from_micros(period_us).as_secs_f64();
        (period_s + self.spare_s).min(AHEAD_S)
    }

    /// Nothing is rendered: the speaker runs dry as it should.
    pub(super) fn rest(&mut self) {
        self.flows = false;
    }

    /// A block is rendered at `now`, with `ahead` frames still to be played before it.
    pub(super) fn block(&mut self, ahead: usize, now: Instant) {
        let dry = self.flows && ahead == 0;
        self.flows = true;
        if dry {
            self.spare_s = (self.spare_s + MORE_S).min(AHEAD_S);
            self.changed = now;
            return;
        }
        if self.spare_s > SPARE_S && now - self.changed >= CALM {
            self.spare_s = (self.spare_s - MORE_S).max(SPARE_S);
            self.changed = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD_US: u64 = 10_000;

    #[test]
    fn only_a_followed_head_shortens_the_lead() {
        let lead = Lead::new(Instant::now());
        assert_eq!(lead.seconds(false, PERIOD_US), AHEAD_S);
        assert_eq!(lead.seconds(true, 0), AHEAD_S);
        assert!((lead.seconds(true, PERIOD_US) - 0.025).abs() < 1e-9);
        // A device that takes much at once is not starved.
        assert_eq!(lead.seconds(true, 500_000), AHEAD_S);
    }

    #[test]
    fn a_speaker_run_dry_gets_a_longer_lead() {
        let now = Instant::now();
        let mut lead = Lead::new(now);
        lead.block(0, now);
        lead.block(300, now);
        let short = lead.seconds(true, PERIOD_US);
        lead.block(0, now);
        assert!(lead.seconds(true, PERIOD_US) > short, "still {short} s");
        for _ in 0..20 {
            lead.block(0, now);
        }
        assert_eq!(lead.seconds(true, PERIOD_US), AHEAD_S);
    }

    #[test]
    fn a_pause_is_no_dry_speaker() {
        let now = Instant::now();
        let mut lead = Lead::new(now);
        let short = lead.seconds(true, PERIOD_US);
        lead.block(0, now);
        lead.rest();
        lead.block(0, now);
        assert_eq!(lead.seconds(true, PERIOD_US), short);
    }

    #[test]
    fn a_lead_that_held_long_is_tried_shorter() {
        let now = Instant::now();
        let mut lead = Lead::new(now);
        let short = lead.seconds(true, PERIOD_US);
        lead.block(300, now);
        lead.block(0, now);
        lead.block(300, now + CALM / 2);
        assert!(lead.seconds(true, PERIOD_US) > short);
        lead.block(300, now + CALM);
        assert_eq!(lead.seconds(true, PERIOD_US), short);
    }
}
