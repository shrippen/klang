//! The loudness of a mono signal over time in three bands, for a waveform that shows bass,
//! mids and highs apart.
//!
//! ```text
//!            ┌─▶ low-pass 200 Hz ──────────────────┐
//!  mono ─────┼─▶ high-pass 200 Hz ─▶ low-pass 2.5k ┼─▶ RMS per slot (50 a second)
//!            └─▶ high-pass 2.5 kHz ────────────────┘
//! ```

use crate::biquad::{Biquad, Q_BUTTERWORTH, design};
use crate::settings::FilterKind;

/// Values per second of each band.
pub const SLOTS_PER_SECOND: u32 = 50;

/// Below it is the low band, above `HIGH_HZ` the high one.
const LOW_HZ: f32 = 200.0;
const HIGH_HZ: f32 = 2_500.0;

/// Samples filtered at once.
const BLOCK: usize = 1024;

/// Low, mid and high, in this order.
pub const BANDS: usize = 3;

pub struct BandMeter {
    rate: u32,
    low: Biquad<1>,
    /// The mids pass a high-pass, then a low-pass.
    mid: [Biquad<1>; 2],
    high: Biquad<1>,
    /// Frames fed, and the sum of squares of the slot under way.
    frames: u64,
    sums: [f64; BANDS],
    count: u32,
    slots: [Vec<f32>; BANDS],
}

impl BandMeter {
    pub fn new(rate: u32) -> BandMeter {
        let filter = |kind, hz| {
            let mut biquad = Biquad::new();
            biquad.set(design(kind, rate, hz, 0.0, Q_BUTTERWORTH), 0);
            biquad
        };
        BandMeter {
            rate: rate.max(1),
            low: filter(FilterKind::LowPass, LOW_HZ),
            mid: [
                filter(FilterKind::HighPass, LOW_HZ),
                filter(FilterKind::LowPass, HIGH_HZ),
            ],
            high: filter(FilterKind::HighPass, HIGH_HZ),
            frames: 0,
            sums: [0.0; BANDS],
            count: 0,
            slots: Default::default(),
        }
    }

    pub fn feed(&mut self, mono: &[f32]) {
        for block in mono.chunks(BLOCK) {
            let mut bands = [[0.0; BLOCK]; BANDS];
            for band in &mut bands {
                band[..block.len()].copy_from_slice(block);
            }
            let [low, mid, high] = &mut bands;
            self.low.run(&mut low[..block.len()]);
            for filter in &mut self.mid {
                filter.run(&mut mid[..block.len()]);
            }
            self.high.run(&mut high[..block.len()]);
            self.count_up(&bands, block.len());
        }
    }

    /// Adds `len` filtered frames to their slots; a slot ends where its 20 ms do, so no
    /// rounding adds up.
    fn count_up(&mut self, bands: &[[f32; BLOCK]; BANDS], len: usize) {
        for at in 0..len {
            for (sum, band) in self.sums.iter_mut().zip(bands) {
                *sum += f64::from(band[at] * band[at]);
            }
            self.count += 1;
            self.frames += 1;
            let done = self.frames * u64::from(SLOTS_PER_SECOND) / u64::from(self.rate);
            if done > self.slots[0].len() as u64 {
                self.close();
            }
        }
    }

    fn close(&mut self) {
        let count = f64::from(self.count.max(1));
        for (sum, slots) in self.sums.iter_mut().zip(&mut self.slots) {
            slots.push((*sum / count).sqrt() as f32);
            *sum = 0.0;
        }
        self.count = 0;
    }

    /// Each band's RMS per slot, all scaled by the loudest of them (all 0 for silence), so
    /// the bands keep their proportions.
    pub fn finish(mut self) -> [Vec<f32>; BANDS] {
        if self.count > 0 {
            self.close();
        }
        let loudest = self.slots.iter().flatten().copied().fold(0.0, f32::max);
        if loudest > 0.0 {
            self.slots
                .iter_mut()
                .flatten()
                .for_each(|value| *value /= loudest);
        }
        self.slots
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const RATE: u32 = 48_000;

    fn tone(hz: f32, seconds: f32, gain: f32) -> Vec<f32> {
        let frames = (RATE as f32 * seconds) as usize;
        (0..frames)
            .map(|n| gain * (TAU * hz * n as f32 / RATE as f32).sin())
            .collect()
    }

    fn measured(rate: u32, mono: &[f32]) -> [Vec<f32>; BANDS] {
        let mut meter = BandMeter::new(rate);
        meter.feed(mono);
        meter.finish()
    }

    #[test]
    fn each_tone_lands_in_its_band() {
        for (hz, loudest) in [(60.0, 0), (800.0, 1), (9_000.0, 2)] {
            let bands = measured(RATE, &tone(hz, 1.0, 0.5));
            // The last slot, once the filters have settled.
            let last: Vec<f32> = bands.iter().map(|band| band[40]).collect();

            // Not 1: a slot holds 1.2 periods of 60 Hz, so its RMS ripples.
            assert!(last[loudest] > 0.85, "{hz}: {last:?}");
            for (other, value) in last.iter().enumerate() {
                assert!(other == loudest || *value < 0.3, "{hz}: {last:?}");
            }
        }
    }

    #[test]
    fn fifty_values_a_second_at_any_rate() {
        for rate in [8_000, 44_100, 48_000, 96_000] {
            let bands = measured(rate, &vec![0.1; rate as usize * 3]);
            for band in bands {
                assert_eq!(band.len(), 150, "{rate}");
            }
        }
        // A last piece of a slot is kept, too.
        assert_eq!(measured(RATE, &vec![0.1; 961])[0].len(), 2);
    }

    #[test]
    fn a_quiet_part_stays_quiet_and_silence_is_zero() {
        let mut mono = tone(60.0, 1.0, 0.5);
        mono.extend(tone(60.0, 1.0, 0.05));

        let low = &measured(RATE, &mono)[0];

        assert!((low[80] - 0.1).abs() < 0.02, "{}", low[80]);
        assert!(
            measured(RATE, &[0.0; 4_800])
                .iter()
                .flatten()
                .all(|v| *v == 0.0)
        );
    }

    #[test]
    fn fed_in_pieces_it_reads_the_same() {
        let mono = tone(440.0, 0.5, 0.3);
        let mut meter = BandMeter::new(RATE);
        for piece in mono.chunks(777) {
            meter.feed(piece);
        }
        assert_eq!(meter.finish(), measured(RATE, &mono));
    }
}
