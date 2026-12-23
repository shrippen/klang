//! Reverb, band limit and level of a finished scene. All run round the loop twice and keep
//! the second pass, so filter states and tails lead over the seam.

use super::{FRAMES, RATE, Ring};
use crate::biquad::{self, Biquad, Q_BUTTERWORTH};
use crate::loudness::Meter;
use crate::settings::FilterKind;

/// Integrated loudness of every loop.
const TARGET_LUFS: f32 = -30.0;
/// Samples bend from here on and never pass `CEILING_DB`.
const KNEE_DB: f32 = -17.0;
const CEILING_DB: f32 = -13.0;
/// Band of every loop: no rumble below, no harsh highs above.
const LOW_CUT_HZ: f32 = 28.0;
const HIGH_CUT_HZ: f32 = 6_000.0;

/// Comb delays in frames, left and right apart for width.
const COMBS: [[usize; 4]; 2] = [[1117, 1361, 1559, 1801], [1151, 1327, 1601, 1759]];
const ALLPASSES: [[usize; 2]; 2] = [[347, 113], [367, 127]];
const ALLPASS_GAIN: f32 = 0.6;
/// How much of a comb's last sample stays in its feedback: darker tails.
const DAMPING: f32 = 0.35;
const WET: f32 = 0.35;

pub(super) fn finish(dry: &mut Ring, send: &Ring, rt60: f32) {
    if rt60 > 0.0 {
        reverb(dry, send, rt60);
    }
    band_limit(dry);
    // Twice: the ceiling takes a little loudness off again.
    for _ in 0..2 {
        level(dry);
    }
}

/// A ring buffer of a fixed delay.
struct Line {
    buf: Vec<f32>,
    pos: usize,
}

impl Line {
    fn new(len: usize) -> Line {
        Line {
            buf: vec![0.0; len],
            pos: 0,
        }
    }

    fn read(&self) -> f32 {
        self.buf[self.pos]
    }

    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.buf.len();
    }
}

fn reverb(dry: &mut Ring, send: &Ring, rt60: f32) {
    for c in 0..2 {
        let mut combs = COMBS[c].map(|len| {
            let gain = 10f32.powf(-3.0 * len as f32 / (rt60 * RATE as f32));
            (Line::new(len), gain, 0.0f32)
        });
        let mut allpasses = ALLPASSES[c].map(Line::new);
        for i in 0..2 * FRAMES {
            let n = i % FRAMES;
            let mut sum = 0.0;
            for (line, gain, damped) in &mut combs {
                let y = line.read();
                *damped = y + DAMPING * (*damped - y);
                line.write(send[n][c] + *gain * *damped);
                sum += y;
            }
            for line in &mut allpasses {
                let old = line.read();
                let new = sum + ALLPASS_GAIN * old;
                line.write(new);
                sum = old - ALLPASS_GAIN * new;
            }
            if i >= FRAMES {
                dry[n][c] += WET * sum;
            }
        }
    }
}

fn band_limit(x: &mut Ring) {
    let design = |kind, hz| biquad::design(kind, RATE, hz, 0.0, Q_BUTTERWORTH);
    let mut filters = [
        Biquad::<2>::with(design(FilterKind::HighPass, LOW_CUT_HZ)),
        Biquad::<2>::with(design(FilterKind::LowPass, HIGH_CUT_HZ)),
        Biquad::<2>::with(design(FilterKind::LowPass, HIGH_CUT_HZ)),
    ];
    for i in 0..2 * FRAMES {
        let n = i % FRAMES;
        let y = filters.iter_mut().fold(x[n], |v, f| f.tick(v));
        if i >= FRAMES {
            x[n] = y;
        }
    }
}

/// Brings the loop to the target loudness, bending what would pass the ceiling.
fn level(x: &mut Ring) {
    let mut meter = Meter::new(RATE);
    meter.feed(x.as_flattened());
    let gain = crate::db(TARGET_LUFS - meter.integrated());
    let (knee, ceiling) = (crate::db(KNEE_DB), crate::db(CEILING_DB));
    let room = ceiling - knee;
    for v in x.as_flattened_mut() {
        let y = *v * gain;
        *v = match y.abs() > knee {
            true => y.signum() * (knee + room * ((y.abs() - knee) / room).tanh()),
            false => y,
        };
    }
}
