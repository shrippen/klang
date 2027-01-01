//! Onset strength over many frequency bands: how much louder each band got since the
//! frame before. A chord or a voice starting counts like a drum, which two broad bands
//! miss, so the tempo found is that of the music and not of its loudest syncope.
//!
//! ```text
//! pcm -> Hann window every hop -> FFT -> 24 bands, log spaced -> log -> mean rise
//! ```

use std::f32::consts::TAU;
use std::ops::Range;

use realfft::RealFftPlanner;

const WINDOW: usize = 512;
const BANDS: usize = 24;
const LOWEST_HZ: f32 = 40.;
const HIGHEST_HZ: f32 = 5_500.;
/// Gain inside the log compression.
const LOG_GAIN: f32 = 100.;
/// How far into the window the end of a frame's hop lies: a sound shows once a quarter
/// of the window is in it.
const HEARD_AT: usize = WINDOW * 3 / 4;

/// The FFT bins of each band that has any; low bands may be narrower than a bin.
fn bands(rate: f32) -> Vec<Range<usize>> {
    let bin = |band: usize| {
        let hz = LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(band as f32 / BANDS as f32);
        ((hz * WINDOW as f32 / rate).ceil() as usize).min(WINDOW / 2 + 1)
    };
    (0..BANDS)
        .map(|band| bin(band)..bin(band + 1))
        .filter(|bins| !bins.is_empty())
        .collect()
}

/// The power of each band, one frame every `hop` samples of `x`.
fn powers(x: &[f32], hop: usize, rate: f32) -> Vec<Vec<f32>> {
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW);
    let (mut input, mut output) = (fft.make_input_vec(), fft.make_output_vec());
    let bands = bands(rate);
    let hann: Vec<f32> = (0..WINDOW)
        .map(|n| 0.5 - 0.5 * (TAU * n as f32 / WINDOW as f32).cos())
        .collect();

    (0..x.len() / hop)
        .map(|frame| {
            for (n, (slot, weight)) in input.iter_mut().zip(&hann).enumerate() {
                let at = ((frame + 1) * hop + n).checked_sub(HEARD_AT);
                *slot = at.and_then(|at| x.get(at)).map_or(0., |s| s * weight);
            }
            // Only a wrong length fails, and these are the planner's own.
            let _ = fft.process(&mut input, &mut output);
            bands
                .iter()
                .map(|bins| output[bins.clone()].iter().map(|c| c.norm_sqr()).sum())
                .collect()
        })
        .collect()
}

/// The mean rise of the bands' log power, per frame; empty for silence.
pub(crate) fn flux(x: &[f32], hop: usize, rate: f32) -> Vec<f32> {
    let powers = powers(x, hop, rate);
    let count = powers.len() * powers.first().map_or(0, Vec::len);
    let mean = powers.iter().flatten().sum::<f32>() / count.max(1) as f32;
    if mean <= 0. {
        return Vec::new();
    }

    let log = |p: f32| (1. + LOG_GAIN * p / mean).ln();
    let mut out = vec![0.];
    out.extend(powers.windows(2).map(|pair| {
        let rise = pair[1]
            .iter()
            .zip(&pair[0])
            .map(|(&now, &before)| (log(now) - log(before)).max(0.));
        rise.sum::<f32>() / pair[1].len() as f32
    }));
    out
}
