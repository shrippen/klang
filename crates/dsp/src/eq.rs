//! Parametric stereo EQ: one biquad per band, in series.

pub mod file;

use std::f64::consts::PI;

use crate::biquad::{Biquad, Coeffs, IDENTITY, design};
use crate::settings::EqSettings;
use crate::util::glide_frames;

/// Bands there is room for from the start, as many as the settings page offers: a new one
/// allocates nothing while music renders.
const ROOM: usize = 10;

pub struct Eq {
    rate: u32,
    bands: Vec<Biquad<2>>,
}

impl Eq {
    pub fn new(rate: u32, settings: &EqSettings) -> Eq {
        let mut eq = Eq {
            rate,
            bands: Vec::with_capacity(ROOM),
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

/// What the EQ does to a steady tone at each of `hz`, in dB, from the same coefficients as
/// the filters: the curve a settings page draws. 0 everywhere while the EQ is off.
pub fn response_db(settings: &EqSettings, rate: u32, hz: &[f32]) -> Vec<f32> {
    let bands: &[_] = match settings.enabled {
        true => &settings.bands,
        false => &[],
    };
    let coeffs: Vec<Coeffs> = bands
        .iter()
        .map(|b| design(b.kind, rate, b.hz, b.gain_db, b.q))
        .collect();

    hz.iter()
        .map(|&hz| {
            let w = 2.0 * PI * f64::from(hz) / f64::from(rate);
            let gain: f64 = coeffs.iter().map(|c| magnitude(c, w)).product();
            crate::to_db(gain as f32)
        })
        .collect()
}

/// |H(e^jw)| of one biquad; in f64, as low frequencies cancel badly in f32.
pub(crate) fn magnitude(c: &Coeffs, w: f64) -> f64 {
    let [b0, b1, b2, a1, a2] = c.map(f64::from);
    let (cos1, sin1) = (w.cos(), w.sin());
    let (cos2, sin2) = ((2.0 * w).cos(), (2.0 * w).sin());
    let above = (b0 + b1 * cos1 + b2 * cos2).hypot(b1 * sin1 + b2 * sin2);
    let below = (1.0 + a1 * cos1 + a2 * cos2).hypot(a1 * sin1 + a2 * sin2);
    above / below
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

    /// The curve says what a measured sine shows, for every kind of band together.
    #[test]
    fn the_curve_is_what_a_sine_measures() {
        let band = |kind, hz, gain_db, q| Band {
            kind,
            hz,
            gain_db,
            q,
        };
        let settings = EqSettings {
            enabled: true,
            bands: vec![
                band(FilterKind::LowShelf, 120.0, 4.0, 0.7),
                band(FilterKind::Peak, 1000.0, -6.0, 2.0),
                band(FilterKind::HighShelf, 6000.0, 3.0, 0.7),
                band(FilterKind::HighPass, 30.0, 0.0, 0.7),
                band(FilterKind::LowPass, 18_000.0, 0.0, 0.7),
                band(FilterKind::Notch, 3000.0, 0.0, 4.0),
            ],
        };

        for hz in [50.0, 120.0, 700.0, 1000.0, 2800.0, 9000.0] {
            let mut eq = Eq::new(RATE, &settings);
            let input = sine(hz, RATE as usize);
            let mut out = input.clone();
            eq.process(&mut out);
            let half = input.len() / 2;
            let measured = crate::to_db(rms(&out[half..]) / rms(&input[half..]));
            let said = response_db(&settings, RATE, &[hz])[0];
            assert!(
                (said - measured).abs() < 0.1,
                "{hz} Hz: {said} against {measured}"
            );
        }
    }

    #[test]
    fn an_eq_that_is_off_is_flat() {
        let settings = EqSettings {
            enabled: false,
            bands: vec![Band {
                kind: FilterKind::Peak,
                hz: 1000.0,
                gain_db: 6.0,
                q: 1.0,
            }],
        };
        assert_eq!(response_db(&settings, RATE, &[1000.0]), [0.0]);
    }
}
