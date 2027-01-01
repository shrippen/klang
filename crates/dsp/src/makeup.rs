//! How much the headphones' curve is made up for, so it sounds as loud as none. From the
//! filters' response, fixed until a setting changes: measured on the music it would pump.
//!
//! ```text
//!  music's spectrum(f) · K-weighting(f)² · |curve(f)|²  ─▶ sum ─▶ dB against no curve
//! ```
//!
//! The profile's preamp only keeps the curve from clipping; the makeup takes it back as far
//! as the loudness needs. Where nothing catches the peaks, only as far as there is room:
//! preamps, curve and equalizer together stay at or under 0 dB at every frequency.

use std::f64::consts::PI;

use crate::biquad::design;
use crate::eq::magnitude;
use crate::loudness::weighting_gain;
use crate::settings::{Band, DspSettings};

// Music stands here as pink noise (the same power in every octave), falling 1.5 dB per
// octave more above 1 kHz, as the long-term spectra of recordings do. Below 40 Hz and above
// 16 kHz there is too little to count.
const LOWEST_HZ: f64 = 40.0;
const HIGHEST_HZ: f64 = 16_000.0;
const FALLS_FROM_HZ: f64 = 1000.0;
const FALL_DB_PER_OCTAVE: f64 = 1.5;

/// Points per octave: a filter of Q 10 still spans some.
const PER_OCTAVE: f64 = 24.0;

/// The highest point looked at for peaks, as a share of the rate.
const TOP_OF_RATE: f64 = 0.49;

/// The gain in dB added to the curve's preamp; 0 where no curve is heard.
pub fn makeup_db(settings: &DspSettings, rate: u32) -> f32 {
    let (curve, preamp_db) = settings.curve_heard();
    // Asked many times a second for the signal path: nothing to work out without a curve.
    if !curve.enabled {
        return 0.0;
    }
    let bands: &[Band] = &curve.bands;

    let needed = -(preamp_db + loudness_db(bands, rate));
    if settings.limiter.enabled {
        return needed;
    }

    let eq: &[Band] = if settings.eq.enabled {
        &settings.eq.bands
    } else {
        &[]
    };
    let top = settings.preamp_db + preamp_db + peak_db(bands, eq, rate);
    needed.min((-top).max(0.0))
}

/// `points` from `low`, `PER_OCTAVE` apart.
fn grid(low: f64, high: f64) -> impl Iterator<Item = f64> {
    let points = ((high / low).log2() * PER_OCTAVE) as usize;

    (0..=points).map(move |i| low * (i as f64 / PER_OCTAVE).exp2())
}

/// |H| of the filters in series at `hz`.
fn gain_at<'a>(bands: impl Iterator<Item = &'a Band>, rate: u32, hz: f64) -> f64 {
    let w = 2.0 * PI * hz / f64::from(rate);

    bands
        .map(|b| magnitude(&design(b.kind, rate, b.hz, b.gain_db, b.q), w))
        .product()
}

/// How much louder `bands` make music, in dB.
fn loudness_db(bands: &[Band], rate: u32) -> f32 {
    let (mut with, mut without) = (0.0, 0.0);
    for hz in grid(LOWEST_HZ, HIGHEST_HZ) {
        let fall = FALL_DB_PER_OCTAVE * (hz / FALLS_FROM_HZ).log2().max(0.0);
        let power = 10f64.powf(-fall / 10.0) * weighting_gain(rate, hz).powi(2);
        without += power;
        with += power * gain_at(bands.iter(), rate, hz).powi(2);
    }
    (10.0 * (with / without).log10()) as f32
}

/// The highest gain of curve and equalizer together, in dB.
fn peak_db(curve: &[Band], eq: &[Band], rate: u32) -> f32 {
    let top = f64::from(rate) * TOP_OF_RATE;
    let all = || curve.iter().chain(eq);
    // The bands' own frequencies too: a narrow peak may fall between two points.
    let own = all().map(|b| f64::from(b.hz).min(top));

    let peak = grid(LOWEST_HZ / 2.0, top)
        .chain(own)
        .map(|hz| gain_at(all(), rate, hz))
        .fold(0.0, f64::max);
    crate::to_db(peak as f32)
}

#[cfg(test)]
mod tests;
