//! How much the headphones' curve is made up for, so it sounds as loud as none. From the
//! filters' response, fixed until a setting changes: measured on the music it would pump.
//!
//! ```text
//!  music's spectrum(f) · K-weighting(f)² · |curve(f)|²  ─▶ sum ─▶ dB against no curve
//! ```
//!
//! The profile's preamp only keeps the curve from clipping; the makeup takes it back as far
//! as the loudness needs, `MOST_DB` at most. Where nothing catches the peaks, only as far as
//! there is room: preamps, curve and equalizer together stay at or under 0 dB at every
//! frequency. As loud as none on average: a song's own spectrum may differ by a dB or two.

use std::f64::consts::PI;

use crate::biquad::{Coeffs, design};
use crate::loudness::weighting;
use crate::settings::{Band, DspSettings};

// Music stands here as pink noise (the same power in every octave) up to 1 kHz, falling 4 dB
// per octave above, close to the mean spectrum of recordings. Below 40 Hz and above 16 kHz
// there is too little to count.
const LOWEST_HZ: f64 = 40.0;
const HIGHEST_HZ: f64 = 16_000.0;
const FALLS_FROM_HZ: f64 = 1000.0;
const FALL_DB_PER_OCTAVE: f64 = 4.0;

/// The most that is made up: 99 % of OPRA's profiles need less, the largest +16.5 dB, and
/// the limiter would then work all through loud music without ReplayGain.
const MOST_DB: f32 = 10.0;

/// Points per octave: the loudness is mostly within 0.1 dB of a grid far finer, 0.45 dB off
/// at worst.
const PER_OCTAVE: f64 = 12.0;

// A narrow peak falls between such points, so peaks are also looked for around each filter's
// pole: this many points to each side, this far apart in widths of the pole (1 - radius).
const AT_A_POLE: i32 = 4;
const POLE_STEP: f64 = 0.25;

/// Points of a response at most: 20 Hz to 0.49 of 192 kHz, the top, and 20 bands' poles.
const POINTS: usize = 384;

/// The highest point looked at, as a share of the rate.
const TOP_OF_RATE: f64 = 0.49;

/// The gain in dB added to the curve's preamp; 0 where no curve is heard.
pub fn makeup_db(settings: &DspSettings, rate: u32) -> f32 {
    let (curve, preamp_db) = settings.curve_heard();
    // Asked many times a second for the signal path: nothing to work out without a curve.
    if !curve.enabled {
        return 0.0;
    }

    let needed = (-(preamp_db + loudness_db(&curve.bands, rate))).min(MOST_DB);
    if settings.limiter.enabled {
        return needed;
    }

    let eq: &[Band] = if settings.eq.enabled {
        &settings.eq.bands
    } else {
        &[]
    };
    let top = settings.preamp_db + preamp_db + peak_db(&curve.bands, eq, rate);
    needed.min((-top).max(0.0))
}

/// The gain in power of filters in series at the points of a frequency grid. Held on the
/// stack: this runs on the audio thread.
struct Response {
    rate: u32,
    len: usize,
    /// sin²(w / 2) of each point.
    at: [f64; POINTS],
    gain: [f64; POINTS],
}

impl Response {
    fn new(rate: u32) -> Response {
        Response {
            rate,
            len: 0,
            at: [0.0; POINTS],
            gain: [1.0; POINTS],
        }
    }

    /// A point at `hz`; one beyond the room is left out.
    fn point(&mut self, hz: f64) {
        if self.len == POINTS {
            return;
        }
        self.at[self.len] = (PI * hz / f64::from(self.rate)).sin().powi(2);
        self.len += 1;
    }

    /// Points from `low` to `high`, `PER_OCTAVE` apart.
    fn span(&mut self, low: f64, high: f64) {
        let points = ((high / low).log2() * PER_OCTAVE) as usize;
        for i in 0..=points {
            self.point(low * (i as f64 / PER_OCTAVE).exp2());
        }
    }

    /// Points around the pole of `c`, where it is not real: there the filter peaks. From the
    /// rounded coefficients, which move a low peak beside the band's frequency.
    fn pole(&mut self, c: &Coeffs, top: f64) {
        let [_, _, _, a1, a2] = c.map(f64::from);
        let radius = a2.max(0.0).sqrt();
        let cos = -a1 / (2.0 * radius);
        if !(-1.0..1.0).contains(&cos) {
            return;
        }

        let (angle, apart) = (cos.acos(), (1.0 - radius) * POLE_STEP);
        for k in -AT_A_POLE..=AT_A_POLE {
            let w = angle + f64::from(k) * apart;
            self.point((w * f64::from(self.rate) / (2.0 * PI)).clamp(0.0, top));
        }
    }

    /// Another filter behind those before. |H|² in sin²(w / 2): low frequencies do not
    /// cancel in it.
    fn through(&mut self, c: &Coeffs) {
        let [b0, b1, b2, a1, a2] = c.map(f64::from);
        let power = |b0: f64, b1: f64, b2: f64| {
            let sum = b0 + b1 + b2;
            (
                sum * sum,
                -4.0 * (b0 * b1 + 4.0 * b0 * b2 + b1 * b2),
                16.0 * b0 * b2,
            )
        };
        let (n0, n1, n2) = power(b0, b1, b2);
        let (d0, d1, d2) = power(1.0, a1, a2);

        for (gain, x) in self.gain.iter_mut().zip(self.at).take(self.len) {
            *gain *= ((n0 + x * (n1 + x * n2)) / (d0 + x * (d1 + x * d2))).max(0.0);
        }
    }

    fn bands(&mut self, bands: &[Band]) {
        for b in bands {
            self.through(&design(b.kind, self.rate, b.hz, b.gain_db, b.q));
        }
    }
}

/// How much louder `bands` make music, in dB.
fn loudness_db(bands: &[Band], rate: u32) -> f32 {
    let high = HIGHEST_HZ.min(f64::from(rate) * TOP_OF_RATE);
    let mut music = Response::new(rate);
    music.span(LOWEST_HZ, high);
    for stage in weighting(rate) {
        music.through(&stage);
    }
    for i in 0..music.len {
        let hz = LOWEST_HZ * (i as f64 / PER_OCTAVE).exp2();
        let fall = FALL_DB_PER_OCTAVE * (hz / FALLS_FROM_HZ).log2().max(0.0);
        music.gain[i] *= 10f64.powf(-fall / 10.0);
    }

    let without: f64 = music.gain[..music.len].iter().sum();
    music.bands(bands);
    let with: f64 = music.gain[..music.len].iter().sum();
    (10.0 * (with / without).log10()) as f32
}

/// The highest gain of curve and equalizer together, in dB.
fn peak_db(curve: &[Band], eq: &[Band], rate: u32) -> f32 {
    let top = f64::from(rate) * TOP_OF_RATE;
    let mut both = Response::new(rate);
    both.point(top);
    both.span(LOWEST_HZ / 2.0, top);
    for b in curve.iter().chain(eq) {
        both.pole(&design(b.kind, rate, b.hz, b.gain_db, b.q), top);
    }

    both.bands(curve);
    both.bands(eq);
    let peak = both.gain[..both.len]
        .iter()
        .fold(0.0, |a: f64, &b| a.max(b));
    (10.0 * peak.log10()) as f32
}

#[cfg(test)]
mod tests;
