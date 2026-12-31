//! A transition between two tracks as curves, and the filter that plays one deck's share.
//!
//! The smart mix planner produces it as is.
//!
//! ```text
//!  time 0 ─────────── step ─── step ─── ... ─── length
//!  outgoing volume  1.0      0.9      ...       0.0     (one value per step)
//!  incoming volume  0.0      0.1      ...       1.0
//! ```

use serde::{Deserialize, Serialize};

use crate::biquad::{Biquad, Coeffs, IDENTITY, Q_BUTTERWORTH, design};
use crate::settings::FilterKind;
use crate::util::glide_frames;

/// Seconds between curve samples of a plain crossfade.
const CROSSFADE_STEP: f64 = 0.05;

/// Which end of a track an excerpt comes from: the tail of the one going out, the head
/// of the one coming in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Head,
    Tail,
}

/// Deck EQ corners of a plain crossfade; the EQ is flat there.
pub(crate) const DEFAULT_BANDS: Bands = Bands {
    high_hz: 4000.0,
    mid_hz: 1000.0,
    mid_q: 0.7,
    bass_hz: 150.0,
};

/// Halvings that find a time to well under a frame.
const HALVINGS: usize = 40;

/// Slack when checking that curves reach `length`.
const COVER_EPS: f64 = 1e-9;

/// Corner frequencies of the three-band deck EQ.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bands {
    pub high_hz: f32,
    pub mid_hz: f32,
    pub mid_q: f32,
    pub bass_hz: f32,
}

/// One deck's curves, each sampled every [`Plan::step`] seconds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DeckCurves {
    /// Linear gain.
    pub volume: Vec<f32>,
    /// Playback rate, 1.0 = unchanged.
    pub speed: Vec<f32>,
    pub high_db: Vec<f32>,
    pub mid_db: Vec<f32>,
    pub bass_db: Vec<f32>,
    pub highpass_hz: Option<Vec<f32>>,
}

/// How to go from one track into the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Seconds into the outgoing track where the transition starts.
    pub start: f64,
    /// Seconds the transition lasts.
    pub length: f64,
    /// Seconds into the incoming track where it starts playing.
    pub entry: f64,
    /// Seconds between curve samples.
    pub step: f64,
    pub bands: Bands,
    pub outgoing: DeckCurves,
    pub incoming: DeckCurves,
}

/// One deck's values at one moment of a plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckState {
    pub volume: f32,
    pub speed: f32,
    pub high_db: f32,
    pub mid_db: f32,
    pub bass_db: f32,
    pub highpass_hz: Option<f32>,
}

impl DeckState {
    /// A deck playing untouched.
    pub const PLAIN: DeckState = DeckState {
        volume: 1.0,
        speed: 1.0,
        high_db: 0.0,
        mid_db: 0.0,
        bass_db: 0.0,
        highpass_hz: None,
    };
}

impl DeckCurves {
    fn lens(&self) -> impl Iterator<Item = usize> {
        let high_pass = self.highpass_hz.iter().map(Vec::len);
        [
            self.volume.len(),
            self.speed.len(),
            self.high_db.len(),
            self.mid_db.len(),
            self.bass_db.len(),
        ]
        .into_iter()
        .chain(high_pass)
    }

    fn all_finite(&self) -> bool {
        let high_pass = self.highpass_hz.iter().flatten();
        [
            &self.volume,
            &self.speed,
            &self.high_db,
            &self.mid_db,
            &self.bass_db,
        ]
        .into_iter()
        .flatten()
        .chain(high_pass)
        .all(|v| v.is_finite())
    }

    /// The state at `pos` steps in, interpolating; an empty curve gives `plain`.
    fn at(&self, pos: f64) -> DeckState {
        let sample = |curve: &[f32], plain: f32| -> f32 {
            let Some(last) = curve.len().checked_sub(1) else {
                return plain;
            };
            let pos = pos.clamp(0.0, last as f64);
            let i = pos.floor() as usize;
            let next = (i + 1).min(last);
            let frac = (pos - i as f64) as f32;
            curve[i] + (curve[next] - curve[i]) * frac
        };
        let plain = DeckState::PLAIN;
        DeckState {
            volume: sample(&self.volume, plain.volume),
            speed: sample(&self.speed, plain.speed),
            high_db: sample(&self.high_db, 0.0),
            mid_db: sample(&self.mid_db, 0.0),
            bass_db: sample(&self.bass_db, 0.0),
            highpass_hz: self.highpass_hz.as_ref().map(|c| sample(c, 0.0)),
        }
    }
}

impl Plan {
    /// An equal-power crossfade of `seconds`, starting `seconds` before the outgoing
    /// track ends (`outgoing_len`). The fallback when no smart plan exists.
    pub fn crossfade(outgoing_len: f64, seconds: f64) -> Plan {
        let length = seconds.min(outgoing_len).max(0.0);
        let points = (length / CROSSFADE_STEP).ceil() as usize + 1;
        let progress = |i: usize| match length > 0.0 {
            true => (i as f64 * CROSSFADE_STEP / length).min(1.0),
            false => 1.0,
        };
        let fade = |f: fn(f64) -> f64| -> Vec<f32> {
            (0..points)
                .map(|i| f(progress(i) * std::f64::consts::FRAC_PI_2) as f32)
                .collect()
        };
        let flat = || vec![0.0; points];
        let deck = |volume| DeckCurves {
            volume,
            speed: vec![1.0; points],
            high_db: flat(),
            mid_db: flat(),
            bass_db: flat(),
            highpass_hz: None,
        };
        Plan {
            start: outgoing_len - length,
            length,
            entry: 0.0,
            step: CROSSFADE_STEP,
            bands: DEFAULT_BANDS,
            outgoing: deck(fade(f64::cos)),
            incoming: deck(fade(f64::sin)),
        }
    }

    /// Position in curve steps; past `length` it is beyond the last sample.
    fn pos(&self, t: f64) -> f64 {
        if t > self.length {
            return f64::MAX;
        }
        match self.step > 0.0 {
            true => t / self.step,
            false => 0.0,
        }
    }

    /// The outgoing deck at `t` seconds into the transition, linearly interpolated.
    /// Before 0 it is the first sample, after `length` the last.
    pub fn outgoing_at(&self, t: f64) -> DeckState {
        self.outgoing.at(self.pos(t))
    }

    /// The incoming deck at `t` seconds into the transition, as [`Plan::outgoing_at`], but
    /// for its speed where that curve is longer than the others.
    pub fn incoming_at(&self, t: f64) -> DeckState {
        let state = self.incoming.at(self.pos(t));
        if t <= self.length || !self.glides() {
            return state;
        }
        DeckState {
            speed: self.incoming.at(t / self.step).speed,
            ..state
        }
    }

    /// Whether the incoming deck's speed goes on after the mix (its tempo gliding back).
    pub fn glides(&self) -> bool {
        self.incoming.speed.len() > self.incoming.volume.len()
    }

    /// Seconds into the transition the incoming deck follows the plan: the mix, or as long
    /// as its speed goes on.
    pub fn incoming_end(&self) -> f64 {
        match self.glides() {
            true => (self.incoming.speed.len() - 1) as f64 * self.step,
            false => self.length,
        }
    }

    /// The second of the incoming track heard `t` seconds into the transition.
    pub fn incoming_second(&self, t: f64) -> f64 {
        let speed = |t: f64| f64::from(self.incoming_at(t).speed);
        let whole = (t / self.step).floor().max(0.0) as usize;
        let mut second = self.entry;
        for index in 0..whole {
            let from = index as f64 * self.step;
            second += (speed(from) + speed(from + self.step)) / 2.0 * self.step;
        }
        let from = whole as f64 * self.step;
        second + (speed(from) + speed(t)) / 2.0 * (t - from)
    }

    /// When the second `second` of the incoming track is heard: the reverse of
    /// [`Plan::incoming_second`].
    pub fn incoming_time(&self, second: f64) -> f64 {
        let end = self.incoming_end();
        let last = self.incoming_second(end);
        let beyond = |from: f64, at: f64, t: f64| {
            let speed = f64::from(self.incoming_at(t).speed);
            t + (at - from) / speed
        };
        if second >= last {
            return beyond(last, second, end);
        }
        if second <= self.entry {
            return beyond(self.entry, second, 0.0);
        }
        let (mut low, mut high) = (0.0, end);
        for _ in 0..HALVINGS {
            let mid = (low + high) / 2.0;
            match self.incoming_second(mid) < second {
                true => low = mid,
                false => high = mid,
            }
        }
        low
    }

    /// Whether every curve has the same length and covers `length` at `step`, and
    /// every value is finite. The engine plays only whole plans.
    pub fn is_whole(&self) -> bool {
        let timing = self.step.is_finite()
            && self.step > 0.0
            && self.length.is_finite()
            && self.length >= 0.0
            && self.start.is_finite()
            && self.entry.is_finite();
        if !timing {
            return false;
        }
        // The incoming speed may go on after the mix: see `glides`.
        let incoming = DeckCurves {
            speed: self.incoming.volume.clone(),
            ..self.incoming.clone()
        };
        let mut lens = self.outgoing.lens().chain(incoming.lens());
        let Some(first) = lens.next() else {
            return false;
        };
        let covers = (first as f64 - 1.0) * self.step + COVER_EPS >= self.length;
        covers
            && first > 0
            && lens.all(|n| n == first)
            && self.incoming.speed.len() >= first
            && self.outgoing.all_finite()
            && self.incoming.all_finite()
    }
}

/// Plays one deck's EQ share of a plan: bass low shelf, mid peak, high shelf, optional
/// high-pass, on stereo frames. Volume and speed are the engine's; this is only the EQ.
pub struct DeckFilter {
    rate: u32,
    bands: Bands,
    bass: Biquad<2>,
    mid: Biquad<2>,
    high: Biquad<2>,
    high_pass: Biquad<2>,
}

impl DeckFilter {
    pub fn new(rate: u32, bands: Bands) -> DeckFilter {
        DeckFilter {
            rate,
            bands,
            bass: Biquad::new(),
            mid: Biquad::new(),
            high: Biquad::new(),
            high_pass: Biquad::new(),
        }
    }

    /// Moves the filter to `state`. Coefficients change without clicks.
    pub fn set(&mut self, state: &DeckState) {
        self.aim(state, glide_frames(self.rate));
    }

    /// Starts at `state`, without a glide.
    pub fn starting(rate: u32, bands: Bands, state: &DeckState) -> DeckFilter {
        let mut filter = DeckFilter::new(rate, bands);
        filter.aim(state, 0);
        filter
    }

    /// Moves the filter to `state` over `frames` frames.
    fn aim(&mut self, state: &DeckState, frames: usize) {
        let (rate, b) = (self.rate, self.bands);
        let shelf = |kind, hz, db| design(kind, rate, hz, db, Q_BUTTERWORTH);
        self.bass.set(
            shelf(FilterKind::LowShelf, b.bass_hz, state.bass_db),
            frames,
        );
        self.mid.set(
            design(FilterKind::Peak, rate, b.mid_hz, state.mid_db, b.mid_q),
            frames,
        );
        self.high.set(
            shelf(FilterKind::HighShelf, b.high_hz, state.high_db),
            frames,
        );
        let high_pass: Coeffs = match state.highpass_hz {
            Some(hz) => design(FilterKind::HighPass, rate, hz, 0.0, Q_BUTTERWORTH),
            None => IDENTITY,
        };
        self.high_pass.set(high_pass, frames);
    }

    /// Filters interleaved stereo frames in place. Flat settings pass audio through untouched.
    pub fn process(&mut self, stereo: &mut [f32]) {
        self.bass.run(stereo);
        self.mid.run(stereo);
        self.high.run(stereo);
        self.high_pass.run(stereo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    #[test]
    fn crossfade_is_equal_power() {
        let plan = Plan::crossfade(200.0, 8.0);
        assert!(plan.is_whole());
        assert_eq!(plan.start, 192.0);
        assert_eq!(plan.length, 8.0);
        for i in 0..=160 {
            let t = i as f64 * 0.05;
            let (o, n) = (plan.outgoing_at(t).volume, plan.incoming_at(t).volume);
            assert!((o * o + n * n - 1.0).abs() < 1e-5, "t={t}");
        }
        assert_eq!(plan.outgoing_at(0.0).volume, 1.0);
        assert!(plan.outgoing_at(8.0).volume.abs() < 1e-6);
        assert!(plan.incoming_at(0.0).volume.abs() < 1e-6);
    }

    #[test]
    fn crossfade_is_clamped_to_track() {
        let plan = Plan::crossfade(3.0, 8.0);
        assert_eq!((plan.start, plan.length), (0.0, 3.0));
        assert!(plan.is_whole());
        assert!(Plan::crossfade(0.0, 5.0).is_whole());
    }

    #[test]
    fn interpolates_and_clamps() {
        let mut plan = Plan::crossfade(10.0, 1.0);
        plan.step = 0.5;
        plan.length = 1.0;
        plan.outgoing.volume = vec![1.0, 0.5, 0.0];
        plan.outgoing.speed = vec![1.0; 3];
        plan.outgoing.high_db = vec![0.0; 3];
        plan.outgoing.mid_db = vec![0.0; 3];
        plan.outgoing.bass_db = vec![0.0; 3];
        plan.incoming = plan.outgoing.clone();
        assert!(plan.is_whole());
        assert!((plan.outgoing_at(0.25).volume - 0.75).abs() < 1e-6);
        assert_eq!(plan.outgoing_at(-5.0).volume, 1.0);
        assert_eq!(plan.outgoing_at(99.0).volume, 0.0);
    }

    #[test]
    fn broken_plans_are_not_whole() {
        let mut short = Plan::crossfade(10.0, 4.0);
        short.outgoing.volume.pop();
        assert!(!short.is_whole());
        let mut nan = Plan::crossfade(10.0, 4.0);
        nan.incoming.bass_db[2] = f32::NAN;
        assert!(!nan.is_whole());
        let mut uneven = Plan::crossfade(10.0, 4.0);
        uneven.incoming.highpass_hz = Some(vec![100.0; 3]);
        assert!(!uneven.is_whole());
        let mut slow = Plan::crossfade(10.0, 4.0);
        slow.length = 20.0;
        assert!(!slow.is_whole());
    }

    /// A speed curve longer than the mix: 2 s of 0.9 after 1 s of mix.
    #[test]
    fn a_longer_speed_curve_counts_after_the_mix_only_for_the_speed() {
        let mut plan = Plan::crossfade(10.0, 1.0);
        plan.entry = 4.0;
        plan.incoming.speed = vec![0.9; 61];

        assert!(plan.is_whole() && plan.glides());
        assert!((plan.incoming_end() - 3.0).abs() < 1e-9);
        let after = plan.incoming_at(2.0);
        assert_eq!((after.speed, after.volume), (0.9, 1.0));
        assert_eq!(plan.outgoing_at(2.0).speed, 1.0);
        assert!((plan.incoming_second(2.0) - 5.8).abs() < 1e-6);
        assert!((plan.incoming_time(5.8) - 2.0).abs() < 1e-6);
        assert!((plan.incoming_time(3.1) + 1.0).abs() < 1e-6);
    }

    #[test]
    fn flat_deck_filter_is_untouched() {
        let mut f = DeckFilter::new(RATE, DEFAULT_BANDS);
        f.set(&DeckState::PLAIN);
        let input: Vec<f32> = (0..9600).map(|n| 0.3 * (n as f32 * 0.01).sin()).collect();
        let mut out = input.clone();
        f.process(&mut out);
        assert_eq!(input, out);
    }

    #[test]
    fn deck_filter_cuts_bass_and_highpass() {
        let tone = |hz: f32| -> Vec<f32> {
            (0..RATE as usize)
                .flat_map(|n| {
                    let x = (2.0 * PI * hz * n as f32 / RATE as f32).sin();
                    [x, x]
                })
                .collect()
        };
        let rms = |b: &[f32]| (b.iter().map(|x| x * x).sum::<f32>() / b.len() as f32).sqrt();
        let mut f = DeckFilter::new(RATE, DEFAULT_BANDS);
        f.set(&DeckState {
            bass_db: -12.0,
            ..DeckState::PLAIN
        });
        let mut low = tone(40.0);
        f.process(&mut low);
        let gain = crate::to_db(rms(&low[RATE as usize..]) / std::f32::consts::FRAC_1_SQRT_2);
        assert!((gain + 12.0).abs() < 1.0, "{gain}");

        let mut f = DeckFilter::new(RATE, DEFAULT_BANDS);
        f.set(&DeckState {
            highpass_hz: Some(500.0),
            ..DeckState::PLAIN
        });
        let mut low = tone(50.0);
        f.process(&mut low);
        assert!(rms(&low[RATE as usize..]) < 0.02);
    }
}
