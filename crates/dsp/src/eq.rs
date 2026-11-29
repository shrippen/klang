//! Parametric stereo EQ: one biquad per band, in series.

use crate::biquad::{Biquad, Coeffs, IDENTITY, design};
use crate::settings::EqSettings;
use crate::util::glide_frames;

pub struct Eq {
    rate: u32,
    bands: Vec<Biquad<2>>,
}

impl Eq {
    pub fn new(rate: u32, settings: &EqSettings) -> Eq {
        let mut eq = Eq {
            rate,
            bands: Vec::new(),
        };
        eq.apply(settings, 0);
        eq
    }

    /// Moves the bands to `settings`; coefficients glide.
    pub fn update(&mut self, settings: &EqSettings) {
        self.apply(settings, glide_frames(self.rate));
    }

    fn apply(&mut self, settings: &EqSettings, frames: usize) {
        let wanted: &[_] = match settings.enabled {
            true => &settings.bands,
            false => &[],
        };
        // Filters are kept, never dropped, so a removed band glides out.
        while self.bands.len() < wanted.len() {
            self.bands.push(Biquad::new());
        }
        for (i, filter) in self.bands.iter_mut().enumerate() {
            let target: Coeffs = match wanted.get(i) {
                Some(b) => design(b.kind, self.rate, b.hz, b.gain_db, b.q),
                None => IDENTITY,
            };
            filter.set(target, frames);
        }
    }

    /// Filters interleaved stereo frames in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        for band in &mut self.bands {
            band.run(stereo);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Band, FilterKind};
    use std::f32::consts::PI;

    const RATE: u32 = 48_000;

    fn sine(hz: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|n| {
                let x = 0.1 * (2.0 * PI * hz * n as f32 / RATE as f32).sin();
                [x, x]
            })
            .collect()
    }

    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
    }

    #[test]
    fn flat_eq_is_transparent() {
        let flat = Band {
            kind: FilterKind::Peak,
            hz: 1000.0,
            gain_db: 0.0,
            q: 1.0,
        };
        let mut eq = Eq::new(
            RATE,
            &EqSettings {
                enabled: true,
                bands: vec![flat; 3],
            },
        );
        let input = sine(440.0, 4800);
        let mut out = input.clone();
        eq.process(&mut out);
        assert_eq!(input, out);
    }

    #[test]
    fn peak_boosts_six_db() {
        let band = Band {
            kind: FilterKind::Peak,
            hz: 1000.0,
            gain_db: 6.0,
            q: 1.0,
        };
        let mut eq = Eq::new(
            RATE,
            &EqSettings {
                enabled: true,
                bands: vec![band],
            },
        );
        let input = sine(1000.0, RATE as usize);
        let mut out = input.clone();
        eq.process(&mut out);
        let half = input.len() / 2;
        let gain = crate::to_db(rms(&out[half..]) / rms(&input[half..]));
        assert!((gain - 6.0).abs() < 0.1, "{gain}");
    }

    #[test]
    fn disabling_glides_back_to_flat() {
        let band = Band {
            kind: FilterKind::Peak,
            hz: 1000.0,
            gain_db: 6.0,
            q: 1.0,
        };
        let mut settings = EqSettings {
            enabled: true,
            bands: vec![band],
        };
        let mut eq = Eq::new(RATE, &settings);
        settings.enabled = false;
        eq.update(&settings);
        let input = sine(1000.0, RATE as usize);
        let mut out = input.clone();
        eq.process(&mut out);
        let tail = input.len() - 2000;
        assert_eq!(input[tail..], out[tail..]);
    }
}
