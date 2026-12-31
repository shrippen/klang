//! Keeps the loudness: a slow make-up gain from what goes in and what comes out.
//!
//! ```text
//!  in  ─▶ K-weighting ─▶ mean power (2 s) ─┐
//!                                          ├─▶ gain = √(in / out)
//!  out ─▶ K-weighting ─▶ mean power (2 s) ─┘
//! ```
//! A fixed gain per variant cannot do this: taking the highs away costs a bright song
//! several dB and a bass-heavy one hardly any. Held still while nothing goes in, or far less
//! than before, so a tail keeps its level; music that stays that quiet is followed anew.

use crate::loudness::Weighting;

/// How fast the powers follow the music.
const FOLLOW_SECONDS: f32 = 2.0;
/// The input counts as silent below this mean square (-60 dB) or this share of the mean so
/// far (-13 dB), judged over `NEAR_SECONDS`.
const SILENT_POWER: f32 = 1e-6;
const SILENT_SHARE: f32 = 0.05;
const NEAR_SECONDS: f32 = 0.05;
/// Far less than before for this long, yet not silent: it is quieter music, not a tail.
const QUIET_SECONDS: f32 = 3.0;
/// What is left of the powers when they are to be found anew: the gain they give stays, and
/// what comes next outweighs them within a tenth of a second.
const KEPT_SHARE: f32 = 0.02;
/// Both powers start here, so the gain starts at 1 and soon follows.
const START_POWER: f32 = 1e-5;
/// The furthest the gain goes, about ±18 dB.
const MOST_GAIN: f32 = 8.0;

pub(super) struct Level {
    weigh_in: Weighting,
    weigh_out: Weighting,
    step: f32,
    near_step: f32,
    near: f32,
    power_in: f32,
    power_out: f32,
    gain: f32,
    /// Frames of quieter music since the last as loud as before.
    quiet: u32,
    most_quiet: u32,
}

impl Level {
    pub(super) fn new(rate: u32) -> Level {
        let step = |seconds: f32| 1.0 - (-1.0 / (seconds * rate as f32)).exp();
        Level {
            weigh_in: Weighting::new(rate),
            weigh_out: Weighting::new(rate),
            step: step(FOLLOW_SECONDS),
            near_step: step(NEAR_SECONDS),
            near: 0.0,
            power_in: START_POWER,
            power_out: START_POWER,
            gain: 1.0,
            quiet: 0,
            most_quiet: (QUIET_SECONDS * rate as f32) as u32,
        }
    }

    pub(super) fn reset(&mut self) {
        self.weigh_in.reset();
        self.weigh_out.reset();
        self.near = 0.0;
        self.power_in = START_POWER;
        self.power_out = START_POWER;
        self.gain = 1.0;
        self.quiet = 0;
    }

    /// Holds the gain for now and lets what comes next decide: for another sound.
    pub(super) fn renew(&mut self) {
        self.weigh_down(KEPT_SHARE);
    }

    /// Takes one frame before and after; gives the gain that makes them equally loud.
    pub(super) fn tick(&mut self, input: [f32; 2], output: [f32; 2]) -> f32 {
        let heard = self.weigh_in.power(input);
        let made = self.weigh_out.power(output);
        self.near += self.near_step * (heard - self.near);
        if self.near < SILENT_POWER {
            return self.gain;
        }
        if self.near < SILENT_SHARE * self.power_in {
            self.quiet += 1;
            if self.quiet < self.most_quiet {
                return self.gain;
            }
            self.weigh_down(KEPT_SHARE * self.near / self.power_in);
        }
        self.quiet = 0;
        self.power_in += self.step * (heard - self.power_in);
        self.power_out += self.step * (made - self.power_out);
        let gain = (self.power_in / self.power_out.max(f32::MIN_POSITIVE)).sqrt();
        self.gain = gain.clamp(1.0 / MOST_GAIN, MOST_GAIN);
        self.gain
    }

    /// Less weight for what was measured, at the same ratio.
    fn weigh_down(&mut self, share: f32) {
        self.power_in *= share;
        self.power_out *= share;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    #[test]
    fn the_gain_holds_when_the_song_ends() {
        let mut level = Level::new(RATE);
        let loud = |n: u32| if n % 100 < 50 { [0.3; 2] } else { [-0.3; 2] };
        let mut before = 1.0;
        for n in 0..RATE * 6 {
            before = level.tick(loud(n), loud(n).map(|s| s * 0.5));
        }
        // The song is over, the tail still sounds.
        let mut after = before;
        for n in 0..RATE * 2 {
            after = level.tick([0.0; 2], loud(n).map(|s| s * 0.2));
        }
        let db = 20.0 * (after / before).log10();
        assert!(db.abs() < 0.5, "{db} dB");
    }
}
