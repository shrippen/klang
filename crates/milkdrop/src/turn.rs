//! When the preset changes. Times are seconds on the caller's clock.

/// Seconds a preset stays at most, before the wait for a bar.
const EVERY: f64 = 30.0;
/// Seconds a change waits for the next bar at most: a bar of 4/4 at 30 beats a minute. A
/// later one is not believed.
const MAX_WAIT: f64 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Free,
    /// Never changes by itself.
    Held,
}

pub struct Turn {
    hold: Hold,
    /// Since when the current preset counts; none before the first `poll`.
    since: Option<f64>,
    /// A change is wanted, by a new song or by time.
    wanted: bool,
    /// The bar the wanted change waits for.
    at: Option<f64>,
}

impl Default for Turn {
    fn default() -> Self {
        Self::new()
    }
}

impl Turn {
    pub fn new() -> Turn {
        Turn {
            hold: Hold::Free,
            since: None,
            wanted: false,
            at: None,
        }
    }

    pub fn set_hold(&mut self, hold: Hold) {
        if hold == self.hold {
            return;
        }
        self.hold = hold;
        self.restart(None);
    }

    pub fn song_changed(&mut self) {
        self.wanted = self.hold == Hold::Free;
    }

    /// Somebody changed the preset: the half minute starts over.
    pub fn by_hand(&mut self, now: f64) {
        self.restart(Some(now));
    }

    /// Whether to change now. `next_bar` is when the next bar starts, if that is known.
    pub fn poll(&mut self, now: f64, next_bar: Option<f64>) -> bool {
        if self.hold == Hold::Held {
            return false;
        }
        let since = *self.since.get_or_insert(now);
        if now < since {
            self.restart(Some(now));
            return false;
        }
        self.wanted |= now - since >= EVERY;
        if !self.wanted {
            return false;
        }
        // the bar waited for has come
        let come = self.at.is_some_and(|at| at <= now && now - at <= MAX_WAIT);
        if !come {
            // asked each time: the song or its tempo may have changed meanwhile
            self.at = next_bar.filter(|bar| bar - now <= MAX_WAIT);
            if self.at.is_some_and(|at| now < at) {
                return false;
            }
        }
        self.restart(Some(now));
        true
    }

    fn restart(&mut self, since: Option<f64>) {
        self.since = since;
        self.wanted = false;
        self.at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f64 = 0.1;

    /// The times between `from` and `to` at which `turn` says to change; bars every `bar`.
    fn changes(turn: &mut Turn, from: f64, to: f64, bar: Option<f64>) -> Vec<f64> {
        let ticks = ((to - from) / TICK).round() as usize;
        (0..=ticks)
            .map(|i| from + i as f64 * TICK)
            .filter(|&now| turn.poll(now, bar.map(|b| (now / b).floor() * b + b)))
            .collect()
    }

    fn near(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < TICK + 1e-6, "{got:?} instead of {want:?}");
        }
    }

    #[test]
    fn changes_every_half_minute() {
        near(&changes(&mut Turn::new(), 0.0, 70.0, None), &[30.0, 60.0]);
    }

    #[test]
    fn waits_for_the_bar() {
        near(&changes(&mut Turn::new(), 0.5, 40.0, Some(1.7)), &[30.6]);
        let mut turn = Turn::new();
        assert!(!turn.poll(0.0, None));
        turn.song_changed();
        near(&changes(&mut turn, 10.5, 15.0, Some(2.0)), &[12.0]);
    }

    #[test]
    fn on_a_bar_at_every_tempo() {
        const FRAME: f64 = 1.0 / 60.0;
        for bpm in 60..=180 {
            let bar = 240.0 / f64::from(bpm);
            for start in 0..8 {
                let start = f64::from(start) * bar / 8.0;
                let mut turn = Turn::new();
                let changed: Vec<f64> = (0..100 * 60)
                    .map(|i| start + f64::from(i) * FRAME)
                    .filter(|&now| turn.poll(now, Some((now / bar).floor() * bar + bar)))
                    .collect();
                assert!(!changed.is_empty());
                for at in changed {
                    let late = at - (at / bar + 1e-9).floor() * bar;
                    assert!(late < FRAME + 1e-6, "{bpm} BPM: {late} s after the bar");
                }
            }
        }
    }

    /// Another song or tempo while a change waits: its bar is asked again.
    #[test]
    fn the_bar_is_the_one_now_known() {
        let mut turn = Turn::new();
        assert!(!turn.poll(0.0, None));
        turn.song_changed();
        assert!(!turn.poll(10.0, Some(12.0)));
        assert!(!turn.poll(11.0, Some(13.5)));
        assert!(!turn.poll(12.0, Some(13.5)), "the bar of the tempo before");
        assert!(turn.poll(13.5, Some(16.0)));
    }

    #[test]
    fn a_far_bar_is_not_waited_for() {
        let mut turn = Turn::new();
        assert!(!turn.poll(0.0, None));
        turn.song_changed();
        assert!(turn.poll(10.5, Some(30.0)));
    }

    #[test]
    fn a_song_restarts_the_half_minute() {
        let mut turn = Turn::new();
        assert!(changes(&mut turn, 0.0, 10.0, None).is_empty());
        turn.song_changed();
        near(&changes(&mut turn, 10.1, 45.0, None), &[10.1, 40.1]);
    }

    #[test]
    fn held_never_by_itself() {
        let mut turn = Turn::new();
        turn.set_hold(Hold::Held);
        turn.song_changed();
        assert!(changes(&mut turn, 0.0, 100.0, None).is_empty());
        // released: nothing left over, a fresh half minute
        turn.set_hold(Hold::Free);
        near(&changes(&mut turn, 100.0, 140.0, None), &[130.0]);
    }

    #[test]
    fn by_hand_restarts_and_drops_what_waited() {
        let mut turn = Turn::new();
        assert!(!turn.poll(0.0, None));
        turn.song_changed();
        assert!(!turn.poll(1.0, Some(2.0)));
        turn.by_hand(1.5);
        near(&changes(&mut turn, 1.6, 40.0, None), &[31.5]);
    }

    #[test]
    fn a_clock_that_goes_back_starts_over() {
        let mut turn = Turn::new();
        assert!(!turn.poll(1000.0, None));
        near(&changes(&mut turn, 0.0, 40.0, None), &[30.0]);
    }
}
