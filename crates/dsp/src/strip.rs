//! A source's own effects, before its level and place: three EQ bands and a high- and a
//! low-pass. Neutral by default: a neutral strip leaves audio untouched.

use crate::biquad::{Biquad, Coeffs, IDENTITY, design};
use crate::mix::{DEFAULT_BANDS, DeckFilter, DeckState};
use crate::settings::FilterKind;
use crate::util::glide_frames;

/// Q of the high- and low-pass: Butterworth, no peak at the corner.
const Q_BUTTERWORTH: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Strip {
    pub bass_db: f32,
    pub mid_db: f32,
    pub high_db: f32,
    /// Lets through what is above it.
    pub highpass_hz: Option<f32>,
    /// Lets through what is below it: far away, behind a wall, under water.
    pub lowpass_hz: Option<f32>,
}

impl Strip {
    pub fn is_neutral(&self) -> bool {
        *self == Strip::default()
    }

    /// Each value that is no number (NaN, infinite) left neutral: it would turn the
    /// filter's state to NaN for good.
    pub fn finite(self) -> Strip {
        let db = |value: f32| if value.is_finite() { value } else { 0.0 };
        let hz = |value: Option<f32>| value.filter(|hz| hz.is_finite());
        Strip {
            bass_db: db(self.bass_db),
            mid_db: db(self.mid_db),
            high_db: db(self.high_db),
            highpass_hz: hz(self.highpass_hz),
            lowpass_hz: hz(self.lowpass_hz),
        }
    }
}

/// Plays a strip on stereo frames; its settings glide.
pub struct StripFilter {
    rate: u32,
    eq: DeckFilter,
    low_pass: Biquad<2>,
}

impl StripFilter {
    /// Starts at `strip`, without a glide: a source sounds through it from its first frame.
    pub fn new(rate: u32, strip: &Strip) -> StripFilter {
        StripFilter {
            rate,
            eq: DeckFilter::starting(rate, DEFAULT_BANDS, &eq(strip)),
            low_pass: Biquad::with(low_pass(rate, strip)),
        }
    }

    /// Glides to `strip`.
    pub fn set(&mut self, strip: &Strip) {
        self.eq.set(&eq(strip));
        self.low_pass
            .set(low_pass(self.rate, strip), glide_frames(self.rate));
    }

    pub fn process(&mut self, stereo: &mut [f32]) {
        self.eq.process(stereo);
        self.low_pass.run(stereo);
    }
}

/// The strip's share a deck filter plays.
fn eq(strip: &Strip) -> DeckState {
    DeckState {
        bass_db: strip.bass_db,
        mid_db: strip.mid_db,
        high_db: strip.high_db,
        highpass_hz: strip.highpass_hz,
        ..DeckState::PLAIN
    }
}

fn low_pass(rate: u32, strip: &Strip) -> Coeffs {
    match strip.lowpass_hz {
        Some(hz) => design(FilterKind::LowPass, rate, hz, 0.0, Q_BUTTERWORTH),
        None => IDENTITY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    /// The peak of a stereo sine at `hz` after `strip`, once it settled.
    fn through(strip: &Strip, hz: f32) -> f32 {
        let mut filter = StripFilter::new(RATE, strip);
        let frames = RATE as usize / 2;
        let mut buf: Vec<f32> = (0..frames)
            .flat_map(|n| {
                let x = (2.0 * PI * hz * n as f32 / RATE as f32).sin() * 0.5;
                [x, x]
            })
            .collect();
        filter.process(&mut buf);
        buf[buf.len() / 2..]
            .iter()
            .fold(0.0f32, |peak, x| peak.max(x.abs()))
    }

    #[test]
    fn neutral_passes_untouched() {
        assert!((through(&Strip::default(), 440.0) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn a_low_pass_takes_the_highs() {
        let strip = Strip {
            lowpass_hz: Some(500.0),
            ..Strip::default()
        };
        assert!(through(&strip, 8000.0) < 0.02);
        assert!(through(&strip, 100.0) > 0.45);
    }

    #[test]
    fn a_high_pass_takes_the_lows() {
        let strip = Strip {
            highpass_hz: Some(2000.0),
            ..Strip::default()
        };
        assert!(through(&strip, 60.0) < 0.02);
        assert!(through(&strip, 10_000.0) > 0.45);
    }

    #[test]
    fn bass_up_is_louder_down_low() {
        let strip = Strip {
            bass_db: 6.0,
            ..Strip::default()
        };
        assert!(through(&strip, 50.0) > 0.85);
    }
}
