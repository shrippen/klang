//! Feed-forward RMS compressor, stereo-linked: one gain for both channels.
//!
//! ```text
//!  in ─┬─▶ power ─▶ dB ─▶ gain computer ─▶ attack/release ─▶ gain ─┐
//!      └───────────────────────────────────────────────────────────▶ × ─▶ out
//! ```

use crate::db;
use crate::settings::CompressorSettings;

/// Window of the RMS detector.
const RMS_SECONDS: f32 = 0.01;

/// Width of the soft knee around the threshold.
const KNEE_DB: f32 = 6.0;

/// Added to the power so silence does not reach log of zero.
const POWER_FLOOR: f32 = 1e-12;

/// Below this the gain counts as 0 dB once the stage is off.
const IDLE_DB: f32 = 1e-3;

pub struct Compressor {
    s: CompressorSettings,
    rate: f32,
    power: f32,
    gain_db: f32,
}

/// One-pole coefficient for a time constant of `ms`.
fn coef(ms: f32, rate: f32) -> f32 {
    if ms <= 0.0 {
        return 1.0;
    }
    1.0 - (-1000.0 / (ms * rate)).exp()
}

impl Compressor {
    pub fn new(rate: u32, settings: &CompressorSettings) -> Compressor {
        Compressor {
            s: *settings,
            rate: rate as f32,
            power: 0.0,
            gain_db: 0.0,
        }
    }

    pub fn update(&mut self, settings: &CompressorSettings) {
        self.s = *settings;
    }

    /// Gain change in dB for a level, before makeup.
    fn reduction(&self, level_db: f32) -> f32 {
        let slope = 1.0 / self.s.ratio.max(1.0) - 1.0;
        let over = level_db - self.s.threshold_db;
        if 2.0 * over < -KNEE_DB {
            return 0.0;
        }
        if 2.0 * over.abs() <= KNEE_DB {
            let x = over + KNEE_DB / 2.0;
            return slope * x * x / (2.0 * KNEE_DB);
        }
        slope * over
    }

    /// Compresses interleaved stereo frames in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        if !self.s.enabled && self.gain_db == 0.0 {
            return;
        }
        let rms = coef(RMS_SECONDS * 1000.0, self.rate);
        let attack = coef(self.s.attack_ms, self.rate);
        let release = coef(self.s.release_ms, self.rate);
        for frame in stereo.as_chunks_mut::<2>().0 {
            let p = (frame[0] * frame[0] + frame[1] * frame[1]) / 2.0;
            self.power += rms * (p - self.power);
            let target = match self.s.enabled {
                true => {
                    self.reduction(10.0 * (self.power + POWER_FLOOR).log10()) + self.s.makeup_db
                }
                false => 0.0,
            };
            let c = if target < self.gain_db {
                attack
            } else {
                release
            };
            self.gain_db += c * (target - self.gain_db);
            if !self.s.enabled && self.gain_db.abs() < IDLE_DB {
                self.gain_db = 0.0;
            }
            let g = db(self.gain_db);
            frame[0] *= g;
            frame[1] *= g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn sine(amp: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let x = amp * (2.0 * PI * 440.0 * n as f32 / RATE as f32).sin();
                [x, x]
            })
            .collect()
    }

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0, |m, x| x.abs().max(m))
    }

    fn active() -> CompressorSettings {
        CompressorSettings {
            enabled: true,
            threshold_db: -20.0,
            ratio: 4.0,
            attack_ms: 5.0,
            release_ms: 50.0,
            makeup_db: 0.0,
        }
    }

    #[test]
    fn disabled_is_untouched() {
        let mut c = Compressor::new(RATE, &CompressorSettings::default());
        let input = sine(0.9, 4800);
        let mut out = input.clone();
        c.process(&mut out);
        assert_eq!(input, out);
    }

    #[test]
    fn loud_signal_is_reduced_to_ratio() {
        let mut c = Compressor::new(RATE, &active());
        // -6 dBFS peak: sine RMS about -9 dB, 11 dB over; 4:1 leaves 2.75 over, 8.25 dB gone.
        let mut buf = sine(0.5, RATE as usize);
        c.process(&mut buf);
        let tail = &buf[buf.len() - 4800..];
        let gain = crate::to_db(peak(tail) / 0.5);
        assert!((gain + 8.25).abs() < 1.0, "{gain}");
    }

    #[test]
    fn quiet_signal_passes() {
        let mut c = Compressor::new(RATE, &active());
        let mut buf = sine(0.01, RATE as usize);
        c.process(&mut buf);
        let tail = &buf[buf.len() - 4800..];
        assert!((peak(tail) - 0.01).abs() < 1e-3);
    }
}
