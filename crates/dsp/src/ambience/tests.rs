use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

use super::*;
use crate::loudness::Meter;

const SECONDS: std::ops::RangeInclusive<usize> = 24..=32;
const RATE: u32 = 32_000;
const TARGET_LUFS: f32 = -30.0;
const LUFS_SPREAD: f32 = 1.5;
const PEAK_DB: f32 = -12.0;

/// Window of the short-time level, 100 ms.
const WINDOW: usize = RATE as usize / 10;

/// Every loop, rendered once for all tests.
fn all() -> &'static HashMap<&'static str, Loop> {
    static ALL: OnceLock<HashMap<&str, Loop>> = OnceLock::new();
    ALL.get_or_init(|| {
        std::thread::scope(|s| {
            let jobs: Vec<_> = NAMES
                .iter()
                .map(|n| (*n, s.spawn(|| render(n).expect("known name"))))
                .collect();
            jobs.into_iter()
                .map(|(n, j)| (n, j.join().expect("renders")))
                .collect()
        })
    })
}

fn channel(l: &Loop, c: usize) -> Vec<f32> {
    l.frames.iter().map(|f| f[c]).collect()
}

fn rms(x: impl Iterator<Item = f32>) -> f32 {
    let (sum, n) = x.fold((0.0f64, 0), |(s, n), v| (s + (v * v) as f64, n + 1));
    (sum / n.max(1) as f64).sqrt() as f32
}

fn sorted(mut x: Vec<f32>) -> Vec<f32> {
    x.sort_by(f32::total_cmp);
    x
}

#[test]
fn names_are_the_modes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/qml/modes/modes.yaml");
    let yaml = std::fs::read_to_string(path).expect("modes.yaml");
    let ids: Vec<&str> = yaml
        .lines()
        .filter_map(|l| l.strip_prefix("- {id: ")?.split(',').next())
        .collect();
    assert_eq!(NAMES, ids.as_slice());
}

#[test]
fn unknown_name_is_none() {
    assert!(render("nothing").is_none());
}

#[test]
fn loops_are_half_a_minute() {
    assert!(!all().is_empty());
    for (name, l) in all() {
        assert_eq!(l.rate, RATE);
        assert!(
            SECONDS.contains(&(l.frames.len() / RATE as usize)),
            "{name}"
        );
    }
}

#[test]
fn seam_is_an_ordinary_step() {
    assert!(!all().is_empty());
    for (name, l) in all() {
        for c in 0..2 {
            let x = channel(l, c);
            let mut steps: Vec<f32> = x.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let at = steps.len() * 99 / 100;
            let usual = *steps.select_nth_unstable_by(at, f32::total_cmp).1;
            let seam = (x[0] - x[x.len() - 1]).abs();
            assert!(seam <= usual, "{name}: step {seam} over {usual}");
        }
    }
}

#[test]
fn level_holds_across_the_seam() {
    assert!(!all().is_empty());
    for (name, l) in all() {
        let x = channel(l, 0);
        let levels = sorted(
            x.as_chunks::<WINDOW>()
                .0
                .iter()
                .map(|w| rms(w.iter().copied()))
                .collect(),
        );
        let (low, high) = (levels[levels.len() / 100], levels[levels.len() - 1]);
        let half = WINDOW / 2;
        let across = rms(x[x.len() - half..].iter().chain(&x[..half]).copied());
        assert!(
            across >= low * 0.7 && across <= high * 1.2,
            "{name}: {across} outside {low}..{high}"
        );
    }
}

#[test]
fn loudness_is_quiet_and_even() {
    assert!(!all().is_empty());
    for (name, l) in all() {
        let mut meter = Meter::new(l.rate);
        meter.feed(l.frames.as_flattened());
        let read = meter.integrated();
        assert!(
            (read - TARGET_LUFS).abs() < LUFS_SPREAD,
            "{name}: {read} LUFS"
        );
    }
}

/// The highest value between the samples too: 4 times oversampled, windowed sinc.
fn true_peak(x: &[f32]) -> f32 {
    const TAPS: usize = 8;
    let kernels: Vec<[f32; 2 * TAPS]> = (1..4)
        .map(|phase| {
            std::array::from_fn(|k| {
                let t = k as f32 - (TAPS - 1) as f32 - phase as f32 / 4.0;
                let sinc = if t == 0.0 {
                    1.0
                } else {
                    (PI * t).sin() / (PI * t)
                };
                sinc * (0.5 + 0.5 * (PI * t / TAPS as f32).cos())
            })
        })
        .collect();
    let n = x.len();
    let mut peak = 0.0f32;
    // Between quiet samples nothing gets near the limit.
    // A signal cut at 6 kHz rises less than 4 dB between its samples.
    let near = crate::db(PEAK_DB - 4.0);
    for i in 0..n {
        peak = peak.max(x[i].abs());
        if x[i].abs() < near && x[(i + 1) % n].abs() < near {
            continue;
        }
        for kernel in &kernels {
            let y: f32 = (0..2 * TAPS)
                .map(|k| kernel[k] * x[(i + n + k - (TAPS - 1)) % n])
                .sum();
            peak = peak.max(y.abs());
        }
    }
    peak
}

#[test]
fn true_peaks_stay_low() {
    assert!(!all().is_empty());
    std::thread::scope(|s| {
        for (name, l) in all() {
            s.spawn(move || {
                for c in 0..2 {
                    let db = crate::to_db(true_peak(&channel(l, c)));
                    assert!(db < PEAK_DB, "{name}: {db} dBFS");
                }
            });
        }
    });
}

#[test]
fn channels_differ() {
    assert!(!all().is_empty());
    for (name, l) in all() {
        let side = rms(l.frames.iter().map(|f| f[0] - f[1]));
        let left = rms(l.frames.iter().map(|f| f[0]));
        assert!(side > 0.1 * left, "{name}: side {side}, left {left}");
    }
}

/// Feature distance under which two loops would count as the same.
const ALIKE: f32 = 1.0;

/// Levels of six bands in dB under the whole, and how much the level moves.
fn features(l: &Loop) -> [f32; 7] {
    const EDGES: [f32; 5] = [120.0, 300.0, 700.0, 1500.0, 3000.0];
    let x = channel(l, 0);
    let mut below = [0.0f32; 5];
    let mut energy = [0.0f64; 6];
    for &v in &x {
        let mut last = 0.0;
        for (band, hz) in EDGES.iter().enumerate() {
            below[band] += (1.0 - (-2.0 * PI * hz / RATE as f32).exp()) * (v - below[band]);
            energy[band] += ((below[band] - last) as f64).powi(2);
            last = below[band];
        }
        energy[5] += ((v - last) as f64).powi(2);
    }
    let total: f64 = energy.iter().sum();
    let levels: Vec<f32> = x
        .as_chunks::<WINDOW>()
        .0
        .iter()
        .map(|w| rms(w.iter().copied()))
        .collect();
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    let var = levels.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / levels.len() as f32;
    std::array::from_fn(|i| match i {
        6 => 10.0 * var.sqrt() / mean,
        _ => 10.0 * (energy[i] / total).log10() as f32,
    })
}

#[test]
fn modes_sound_unlike() {
    assert!(!all().is_empty());
    let seen: Vec<_> = NAMES.iter().map(|n| (n, features(&all()[n]))).collect();
    for (i, (a, x)) in seen.iter().enumerate() {
        for (b, y) in &seen[i + 1..] {
            let apart: f32 = x.iter().zip(y).map(|(p, q)| (p - q).abs()).sum();
            assert!(apart > ALIKE, "{a} and {b}: {apart}");
        }
    }
}

#[test]
fn renders_the_same_twice() {
    for name in ["wetter", "puls", "linie"] {
        assert!(render(name).as_ref() == all().get(name), "{name}");
    }
}
