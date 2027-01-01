//! EBU R128 loudness meter for stereo: K-weighting, momentary (400 ms), short-term (3 s)
//! and gated integrated loudness, in LUFS.
//!
//! ```text
//!  L,R ─▶ high shelf ─▶ high-pass ─▶ mean square per 100 ms ─┬─▶ last 4  = momentary
//!        (K-weighting, ITU-R BS.1770)                         ├─▶ last 30 = short-term
//!                                                             └─▶ histogram ─▶ gates ─▶ integrated
//! ```

use crate::biquad::{Biquad, Coeffs};
use crate::eq::magnitude;

/// What silence reads as.
pub const SILENCE_LUFS: f32 = -120.0;

/// BS.1770 offset that makes a full-scale 997 Hz sine read -3.01 LUFS.
const OFFSET_LU: f32 = -0.691;

/// Sub-blocks per second; a 400 ms gating block is 4 of them (75 % overlap).
const SUBS_PER_SECOND: u32 = 10;
const MOMENTARY_SUBS: usize = 4;
const SHORT_TERM_SUBS: usize = 30;

/// Histogram of gating blocks, 0.1 LU wide from -70 to +10 LUFS.
const HIST_MIN_LUFS: f32 = -70.0;
const HIST_MAX_LUFS: f32 = 10.0;
const HIST_STEP: f32 = 0.1;
const HIST_BINS: usize = ((HIST_MAX_LUFS - HIST_MIN_LUFS) / HIST_STEP) as usize;

/// The relative gate sits this far below the loudness of the blocks above the absolute gate.
const RELATIVE_GATE_LU: f32 = 10.0;

/// Stage 1 of the K-weighting: a high shelf of about +4 dB above 1.7 kHz.
fn shelf(rate: u32) -> Coeffs {
    const F0: f64 = 1681.974450955533;
    const GAIN_DB: f64 = 3.999843853973347;
    const Q: f64 = 0.7071752369554196;
    const VB_EXP: f64 = 0.4996667741545416;
    let k = (std::f64::consts::PI * F0 / rate as f64).tan();
    let vh = 10f64.powf(GAIN_DB / 20.0);
    let vb = vh.powf(VB_EXP);
    let a0 = 1.0 + k / Q + k * k;
    [
        ((vh + vb * k / Q + k * k) / a0) as f32,
        (2.0 * (k * k - vh) / a0) as f32,
        ((vh - vb * k / Q + k * k) / a0) as f32,
        (2.0 * (k * k - 1.0) / a0) as f32,
        ((1.0 - k / Q + k * k) / a0) as f32,
    ]
}

/// Stage 2: a high-pass near 38 Hz.
fn high_pass(rate: u32) -> Coeffs {
    const F0: f64 = 38.13547087602444;
    const Q: f64 = 0.5003270373238773;
    let k = (std::f64::consts::PI * F0 / rate as f64).tan();
    let a0 = 1.0 + k / Q + k * k;
    [
        1.0,
        -2.0,
        1.0,
        (2.0 * (k * k - 1.0) / a0) as f32,
        ((1.0 - k / Q + k * k) / a0) as f32,
    ]
}

/// |H| of the K-weighting at `hz`: what the ear counts of a tone.
pub(crate) fn weighting_gain(rate: u32, hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / f64::from(rate);
    magnitude(&shelf(rate), w) * magnitude(&high_pass(rate), w)
}

/// Mean square to LUFS.
fn lufs(power: f64) -> f32 {
    if power <= 0.0 {
        return SILENCE_LUFS;
    }
    (OFFSET_LU + 10.0 * power.log10() as f32).max(SILENCE_LUFS)
}

/// The K-weighting alone, frame by frame: what a sample counts for the ear.
pub(crate) struct Weighting {
    shelf: Biquad<2>,
    high_pass: Biquad<2>,
}

impl Weighting {
    pub(crate) fn new(rate: u32) -> Weighting {
        Weighting {
            shelf: Biquad::with(shelf(rate)),
            high_pass: Biquad::with(high_pass(rate)),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.shelf.reset();
        self.high_pass.reset();
    }

    /// The weighted power of one stereo frame, both sides added.
    pub(crate) fn power(&mut self, frame: [f32; 2]) -> f32 {
        let y = self.high_pass.tick(self.shelf.tick(frame));
        self.shelf.flush();
        self.high_pass.flush();
        y[0] * y[0] + y[1] * y[1]
    }
}

pub struct Meter {
    rate: u32,
    shelf: Biquad<2>,
    high_pass: Biquad<2>,
    sub_len: usize,
    sub_frames: usize,
    sub_sum: f64,
    subs: [f64; SHORT_TERM_SUBS],
    sub_pos: usize,
    sub_filled: usize,
    bin_count: Vec<u32>,
    bin_power: Vec<f64>,
    momentary: f32,
    short_term: f32,
}

impl Meter {
    pub fn new(rate: u32) -> Meter {
        Meter {
            rate,
            shelf: Biquad::with(shelf(rate)),
            high_pass: Biquad::with(high_pass(rate)),
            sub_len: (rate / SUBS_PER_SECOND) as usize,
            sub_frames: 0,
            sub_sum: 0.0,
            subs: [0.0; SHORT_TERM_SUBS],
            sub_pos: 0,
            sub_filled: 0,
            bin_count: vec![0; HIST_BINS],
            bin_power: vec![0.0; HIST_BINS],
            momentary: SILENCE_LUFS,
            short_term: SILENCE_LUFS,
        }
    }

    /// Forgets everything measured, for a new programme.
    pub fn reset(&mut self) {
        *self = Meter::new(self.rate);
    }

    /// Takes interleaved stereo frames.
    pub fn feed(&mut self, stereo: &[f32]) {
        for frame in stereo.as_chunks::<2>().0 {
            let y = self.high_pass.tick(self.shelf.tick([frame[0], frame[1]]));
            self.sub_sum += (y[0] * y[0] + y[1] * y[1]) as f64;
            self.sub_frames += 1;
            if self.sub_frames == self.sub_len {
                self.finish_sub();
            }
        }
    }

    /// Loudness of the last 400 ms.
    pub fn momentary(&self) -> f32 {
        self.momentary
    }

    /// Loudness of the last 3 s; of what there is yet during the first 3 s.
    pub fn short_term(&self) -> f32 {
        self.short_term
    }

    /// Mean of the last `count` sub-blocks, or of what there is.
    fn recent_power(&self, count: usize) -> f64 {
        let n = count.min(self.sub_filled);
        let sum: f64 = (0..n)
            .map(|i| self.subs[(self.sub_pos + SHORT_TERM_SUBS - 1 - i) % SHORT_TERM_SUBS])
            .sum();
        sum / n.max(1) as f64
    }

    fn finish_sub(&mut self) {
        self.subs[self.sub_pos] = self.sub_sum / self.sub_len as f64;
        self.sub_pos = (self.sub_pos + 1) % SHORT_TERM_SUBS;
        self.sub_filled = (self.sub_filled + 1).min(SHORT_TERM_SUBS);
        self.sub_sum = 0.0;
        self.sub_frames = 0;
        let block = self.recent_power(MOMENTARY_SUBS);
        self.momentary = lufs(block);
        self.short_term = lufs(self.recent_power(SHORT_TERM_SUBS));
        if self.sub_filled < MOMENTARY_SUBS || self.momentary < HIST_MIN_LUFS {
            return;
        }
        let bin = ((self.momentary - HIST_MIN_LUFS) / HIST_STEP) as usize;
        let bin = bin.min(HIST_BINS - 1);
        self.bin_count[bin] += 1;
        self.bin_power[bin] += block;
    }

    /// Mean power and count of the bins from `first` on.
    fn sums_from(&self, first: usize) -> (f64, u64) {
        let power: f64 = self.bin_power[first..].iter().sum();
        let count: u64 = self.bin_count[first..].iter().map(|c| *c as u64).sum();
        (power, count)
    }

    /// Gated loudness of everything fed since the start or `reset`.
    pub fn integrated(&self) -> f32 {
        let (power, count) = self.sums_from(0);
        if count == 0 {
            return SILENCE_LUFS;
        }
        let gate = lufs(power / count as f64) - RELATIVE_GATE_LU;
        let first = ((gate - HIST_MIN_LUFS) / HIST_STEP).ceil().max(0.0) as usize;
        let (power, count) = self.sums_from(first.min(HIST_BINS - 1));
        if count == 0 {
            return SILENCE_LUFS;
        }
        lufs(power / count as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn sine(db: f32, seconds: f32) -> Vec<f32> {
        let amp = crate::db(db);
        (0..(RATE as f32 * seconds) as usize)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * 1000.0 * n as f32 / RATE as f32).sin();
                [x, x]
            })
            .collect()
    }

    #[test]
    fn reference_sine_reads_its_level() {
        for level in [-23.0, -20.0] {
            let mut m = Meter::new(RATE);
            m.feed(&sine(level, 5.0));
            for read in [m.momentary(), m.short_term(), m.integrated()] {
                assert!((read - level).abs() < 0.5, "{level}: {read}");
            }
        }
    }

    #[test]
    fn silence_reads_floor() {
        let mut m = Meter::new(RATE);
        m.feed(&vec![0.0; 2 * RATE as usize]);
        assert_eq!(m.momentary(), SILENCE_LUFS);
        assert_eq!(m.integrated(), SILENCE_LUFS);
    }

    #[test]
    fn relative_gate_ignores_quiet_parts() {
        let mut m = Meter::new(RATE);
        m.feed(&sine(-20.0, 5.0));
        m.feed(&sine(-50.0, 5.0));
        let read = m.integrated();
        assert!((read + 20.0).abs() < 0.5, "{read}");
        assert!(m.momentary() < -45.0);
    }
}
