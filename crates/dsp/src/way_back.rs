//! The way of a source back to its own tempo: it begins at another, holds it, and returns
//! without a corner. Its own thing: no plan's curves carry it, so what ends a curve leaves it
//! and the other way round.
//!
//! ```text
//!  tempo  from ━━━━━━━━━━╲__                     change     _________
//!                            ╲__                per second  /         \
//!  1                            ╲━━━━━━                ____/           \___
//!         0         begin_s       end_s                    ease      ease
//! ```
//! Times are seconds heard since the source began. The speed may as well be a pitch: the
//! factor on the frequencies of a source moved by a semitone.

use serde::{Deserialize, Serialize};

/// Halvings that find a time to well under a frame.
const HALVINGS: usize = 50;

/// How a source comes back to tempo 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WayBack {
    /// Its speed from the start until the way back begins.
    pub from: f32,
    /// When the way back begins.
    pub begin_s: f64,
    /// How long it takes.
    pub length_s: f64,
    /// How long the change takes to set in, and to die away; at most half of `length_s`.
    pub ease_s: f64,
}

impl WayBack {
    /// When the source is at its own tempo again.
    pub fn end_s(&self) -> f64 {
        self.begin_s + self.length_s
    }

    /// The speed `t` seconds in.
    pub fn speed(&self, t: f64) -> f64 {
        let off = f64::from(self.from) - 1.0;
        1.0 + off * (1.0 - self.gone(self.eased(t)))
    }

    /// Seconds of the song played `t` seconds in.
    pub fn played(&self, t: f64) -> f64 {
        let from = f64::from(self.from);
        if t <= self.begin_s {
            return from * t;
        }

        let u = self.eased(t);
        let back = from * u - (from - 1.0) * self.area(u);
        from * self.begin_s + self.ease_s * back + (t - self.end_s()).max(0.0)
    }

    /// When `second` of the song, counted from where it began, is heard: the reverse of
    /// [`WayBack::played`].
    pub fn time_of(&self, second: f64) -> f64 {
        let (held, all) = (self.played(self.begin_s), self.played(self.end_s()));
        if second <= held {
            return second / f64::from(self.from);
        }
        if second >= all {
            return self.end_s() + second - all;
        }

        let (mut low, mut high) = (self.begin_s, self.end_s());
        for _ in 0..HALVINGS {
            let mid = (low + high) / 2.0;
            match self.played(mid) < second {
                true => low = mid,
                false => high = mid,
            }
        }
        low
    }

    /// How far into the way back `t` is, in times the ease.
    fn eased(&self, t: f64) -> f64 {
        ((t - self.begin_s) / self.ease_s).clamp(0.0, self.length_s / self.ease_s)
    }

    /// The share of the way gone at `u`: the change sets in, stays, dies away.
    fn gone(&self, u: f64) -> f64 {
        let all = self.length_s / self.ease_s;
        let most = 1.0 / (all - 1.0);
        if u < 1.0 {
            return most * u * u / 2.0;
        }
        if u <= all - 1.0 {
            return most * (u - 0.5);
        }
        1.0 - most * (all - u).powi(2) / 2.0
    }

    /// The area under `gone` up to `u`.
    fn area(&self, u: f64) -> f64 {
        let all = self.length_s / self.ease_s;
        let most = 1.0 / (all - 1.0);
        let middle = |u: f64| most / 6.0 + most * ((u - 0.5).powi(2) - 0.25) / 2.0;
        if u < 1.0 {
            return most * u.powi(3) / 6.0;
        }
        if u <= all - 1.0 {
            return middle(u);
        }
        middle(all - 1.0) + (u - all + 1.0) - most * (1.0 - (all - u).powi(3)) / 6.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACK: WayBack = WayBack {
        from: 1.06,
        begin_s: 4.0,
        length_s: 32.0,
        ease_s: 2.0,
    };

    #[test]
    fn it_holds_then_returns_without_a_corner() {
        assert_eq!(BACK.speed(0.0), f64::from(BACK.from));
        assert_eq!(BACK.speed(BACK.begin_s), f64::from(BACK.from));
        assert_eq!(BACK.speed(BACK.end_s()), 1.0);
        assert_eq!(BACK.speed(100.0), 1.0);

        let mut last = 0.0;
        for i in 0..800 {
            let t = f64::from(i) * 0.05;
            let step = BACK.speed(t + 0.05) - BACK.speed(t);
            assert!(step <= 1e-9, "turns back at {t}");
            // The change itself sets in and dies away.
            assert!((step - last).abs() < 1e-4, "a corner at {t}");
            last = step;
        }
    }

    #[test]
    fn what_is_played_is_the_speed_summed_and_time_finds_it_again() {
        let mut summed = 0.0;
        for i in 0..40_000 {
            let t = f64::from(i) * 0.001;
            assert!((BACK.played(t) - summed).abs() < 1e-5, "at {t}");
            assert!((BACK.time_of(BACK.played(t)) - t).abs() < 1e-5, "at {t}");
            summed += BACK.speed(t + 0.0005) * 0.001;
        }
        assert!((BACK.time_of(-1.06) + 1.0).abs() < 1e-6);
    }
}
