//! Two files that belong together, each converted by itself, against both converted as one.

use std::f64::consts::TAU;

use super::*;

const RATES: [(u32, u32); 3] = [(44_100, 48_000), (96_000, 48_000), (48_000, 44_100)];
/// Output frames on each side of the seam that are compared.
const AROUND: usize = 600;

/// One file: `signal` from second `from` for a second, at `rate_in`, converted.
fn converted(
    signal: impl Fn(usize, u32) -> f32,
    from: u32,
    seconds: u32,
    rates: (u32, u32),
) -> Vec<f32> {
    let (rate_in, rate_out) = rates;
    let mut converter = Converter::new(rate_in, rate_out).unwrap();
    let frames = (from * rate_in) as usize..((from + seconds) * rate_in) as usize;
    let plane: Vec<f32> = frames.map(|frame| signal(frame, rate_in)).collect();
    let mut planes = [plane.clone(), plane];
    let mut out = Vec::new();
    converter.finish(&mut planes, &mut out).unwrap();
    out.into_iter().step_by(2).collect()
}

/// The largest difference at the seam between two files and one of both.
fn off(signal: impl Fn(usize, u32) -> f32 + Copy, rates: (u32, u32)) -> f32 {
    let whole = converted(signal, 0, 2, rates);
    let mut split = converted(signal, 0, 1, rates);
    split.extend(converted(signal, 1, 1, rates));
    assert_eq!(split.len(), whole.len(), "frames at {rates:?}");

    let seam = rates.1 as usize;
    (seam - AROUND..seam + AROUND)
        .map(|frame| (split[frame] - whole[frame]).abs())
        .fold(0.0, f32::max)
}

fn sine(frame: usize, rate: u32, hz: f64) -> f32 {
    (frame as f64 / f64::from(rate) * hz * TAU).sin() as f32
}

/// A quarter turn past zero at the seam: cut where it is loudest.
fn tone(frame: usize, rate: u32) -> f32 {
    0.25 * sine(frame, rate, 440.25)
}

fn chord(frame: usize, rate: u32) -> f32 {
    [110.25, 440.25, 1870.25, 7100.25]
        .iter()
        .map(|hz| 0.1 * sine(frame, rate, *hz))
        .sum()
}

/// Many tones of unlike pitch and phase up to 18 kHz: close to noise, the same at any rate.
fn dense(frame: usize, rate: u32) -> f32 {
    (1..=150)
        .map(|n| {
            let hz = f64::from(n) * 119.7 + f64::from(n * n % 37);
            let phase = f64::from(n * n) * 0.7;
            0.01 * (frame as f64 / f64::from(rate) * hz * TAU + phase).sin() as f32
        })
        .sum()
}

/// Silent for a tenth of a second on both sides of the seam.
fn rests(frame: usize, rate: u32) -> f32 {
    let t = frame as f64 / f64::from(rate);
    if (t - 1.0).abs() < 0.1 {
        return 0.0;
    }
    chord(frame, rate)
}

#[test]
fn a_seam_between_two_converted_files_does_not_swing() {
    let mut swings = Vec::new();
    for rates in RATES {
        let measured = [
            ("tone", off(tone, rates), 0.005),
            ("chord", off(chord, rates), 0.02),
            ("dense", off(dense, rates), 0.005),
            ("rests", off(rests, rates), 1e-6),
        ];
        for (name, off, limit) in measured {
            if off > limit {
                swings.push(format!("{rates:?} {name}: {off}"));
            }
        }
    }
    assert!(swings.is_empty(), "off at the seam: {swings:#?}");
}

/// Files of a few frames, all but exactly predictable: the converter must neither panic nor
/// make them loud.
#[test]
fn a_file_of_a_few_frames_converts_quietly() {
    const SIXTEEN: Option<f32> = Some(32_768.0);
    let cases = [
        ((48_000, 44_100), 12, 123.0, None),
        ((48_000, 44_100), 10, 179.0, SIXTEEN),
        ((96_000, 48_000), 10, 358.0, SIXTEEN),
    ];
    for (rates, frames, hz, steps) in cases {
        let sample = |frame: usize| {
            let turn = TAU * hz * frame as f64 / f64::from(rates.0);
            let value = (0.3 + 0.5 * (turn + 1.0).sin()) as f32;
            steps.map_or(value, |steps: f32| (value * steps).round() / steps)
        };
        let plane: Vec<f32> = (0..frames).map(sample).collect();
        let mut converter = Converter::new(rates.0, rates.1).unwrap();
        let mut planes = [plane.clone(), plane];
        let mut out = Vec::new();
        converter.finish(&mut planes, &mut out).unwrap();

        let peak = out
            .iter()
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        assert!(peak < 1.0, "{rates:?}, {frames} frames at {hz} Hz: {peak}");
    }
}
