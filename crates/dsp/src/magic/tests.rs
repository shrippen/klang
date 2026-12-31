#![expect(clippy::print_stdout, reason = "the measured values are what they say")]

use std::f32::consts::PI;

use realfft::RealFftPlanner;

use super::reverb::Reverb;
use super::{Magic, Variant};
use crate::biquad::{Biquad, design};
use crate::loudness::Meter;
use crate::settings::FilterKind;

const RATE: u32 = 48_000;
const BLOCK: usize = 512;
const SILENCE: f32 = 3.162e-5; // -90 dBFS
/// How far the loudness may move from the original.
const LOUDNESS_LU: f32 = 1.5;
/// How long the loudness is measured.
const LOUDNESS_S: f32 = 5.0;

/// Seeded white noise in -1..1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

/// Stereo pink-ish noise, partly common to both sides, like a mix.
fn pink(seconds: f32, amp: f32) -> Vec<f32> {
    let mut noise = [Noise(1), Noise(2), Noise(3)];
    let mut state = [[0.0f32; 3]; 3];
    let mut next = |i: usize| {
        let white = noise[i].next();
        let s = &mut state[i];
        s[0] = 0.99765 * s[0] + white * 0.099;
        s[1] = 0.963 * s[1] + white * 0.2965;
        s[2] = 0.57 * s[2] + white * 1.0527;
        (s[0] + s[1] + s[2] + white * 0.1848) * 0.2
    };
    (0..(RATE as f32 * seconds) as usize)
        .flat_map(|_| {
            let mid = next(0);
            [amp * (mid + 0.4 * next(1)), amp * (mid + 0.4 * next(2))]
        })
        .collect()
}

fn run(magic: &mut Magic, buf: &mut [f32]) {
    for block in buf.chunks_mut(BLOCK * 2) {
        magic.process(block);
    }
}

fn played(variant: Variant, amount: f32, input: &[f32]) -> Vec<f32> {
    let mut out = input.to_vec();
    run(&mut Magic::new(RATE, variant, amount), &mut out);
    out
}

fn impulse(frames: usize) -> Vec<f32> {
    let mut buf = vec![0.0; frames * 2];
    buf[0] = 1.0;
    buf[1] = 1.0;
    buf
}

/// The reverb alone, answering a click.
fn response(rate: u32, variant: Variant, seconds: f32) -> Vec<[f32; 2]> {
    let mut reverb = Reverb::new(rate);
    reverb.load(&variant.recipe().room);
    (0..(rate as f32 * seconds) as usize)
        .map(|n| reverb.tick(if n == 0 { [1.0; 2] } else { [0.0; 2] }))
        .collect()
}

/// Reverb time around 1 kHz from the backward-summed energy, -5 to -35 dB, doubled.
fn t60(rate: u32, variant: Variant) -> f32 {
    let mids = variant.recipe().room.t60[1];
    let mut band = Biquad::<1>::with(design(FilterKind::Peak, rate, 1000.0, 0.0, 1.0));
    let low = design(FilterKind::HighPass, rate, 700.0, 0.0, 0.707);
    let high = design(FilterKind::LowPass, rate, 1400.0, 0.0, 0.707);
    let mut chain = [Biquad::<1>::with(low), Biquad::with(high)];
    let energy: Vec<f64> = response(rate, variant, mids * 1.5 + 0.3)
        .iter()
        .map(|y| {
            let mut x = band.tick([y[0]]);
            for f in &mut chain {
                x = f.tick(x);
            }
            (x[0] * x[0]) as f64
        })
        .collect();
    let mut sum = 0.0;
    let mut left: Vec<f64> = energy
        .iter()
        .rev()
        .map(|e| {
            sum += e;
            sum
        })
        .collect();
    left.reverse();
    let at = |db: f64| {
        left.iter()
            .position(|e| *e < left[0] * 10f64.powf(db / 10.0))
            .unwrap()
    };
    (at(-35.0) - at(-5.0)) as f32 * 2.0 / rate as f32
}

fn rms(x: impl Iterator<Item = f32>) -> f32 {
    let (mut sum, mut n) = (0.0f64, 0usize);
    for v in x {
        sum += (v * v) as f64;
        n += 1;
    }
    ((sum / n.max(1) as f64).sqrt()) as f32
}

fn lufs(x: &[f32]) -> f32 {
    let mut meter = Meter::new(RATE);
    meter.feed(x);
    meter.integrated()
}

#[test]
fn amount_zero_is_bit_identical() {
    let input = pink(1.0, 0.5);
    for variant in Variant::ALL {
        assert!(played(variant, 0.0, &input) == input, "{variant:?}");

        // Also after it was on and is turned off again.
        let mut magic = Magic::new(RATE, variant, 1.0);
        run(&mut magic, &mut input.clone());
        magic.set(variant, 0.0);
        run(&mut magic, &mut input.clone());
        let mut after = input.clone();
        run(&mut magic, &mut after);
        assert!(after == input, "{variant:?} after off");
    }
}

#[test]
fn full_amount_changes_the_sound() {
    let input = pink(1.0, 0.3);
    for variant in Variant::ALL {
        assert!(played(variant, 1.0, &input) != input, "{variant:?}");
    }
}

#[test]
fn silence_stays_silence() {
    for variant in Variant::ALL {
        let out = played(variant, 1.0, &vec![0.0; RATE as usize * 2]);
        assert!(out.iter().all(|x| *x == 0.0), "{variant:?}");
    }
}

#[test]
fn tail_dies_without_denormals() {
    for variant in Variant::ALL {
        let t = variant.recipe().room.t60;
        let longest = t[0].max(t[1]);
        let mut magic = Magic::new(RATE, variant, 1.0);
        let mut buf = impulse((RATE as f32 * (longest * 1.7 + 0.5)) as usize);
        run(&mut magic, &mut buf);
        let end = &buf[buf.len() - RATE as usize / 5..];
        assert!(end.iter().all(|x| x.abs() < SILENCE), "{variant:?}");

        // It ends in real zeros, and no subnormal ever leaves.
        let mut rest = vec![0.0; (RATE as f32 * longest * 6.0) as usize * 2];
        run(&mut magic, &mut rest);
        assert!(
            buf.iter().chain(&rest).all(|x| !x.is_subnormal()),
            "{variant:?}"
        );
        let left = rest[rest.len() - BLOCK..]
            .iter()
            .fold(0.0f32, |p, x| p.max(x.abs()));
        assert!(left == 0.0, "{variant:?}: {left:e}");
    }
}

#[test]
fn full_scale_stays_bounded() {
    let mut noise = Noise(7);
    let square: Vec<f32> = (0..RATE as usize * 6)
        .flat_map(|n| {
            let x = if (n / 480) % 2 == 0 { 1.0 } else { -1.0 };
            [
                x,
                if n < RATE as usize * 3 {
                    x
                } else {
                    noise.next()
                },
            ]
        })
        .collect();
    for variant in Variant::ALL {
        let out = played(variant, 1.0, &square);
        let peak = out.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        assert!(out.iter().all(|x| x.is_finite()), "{variant:?}");
        assert!(peak < 6.0, "{variant:?}: {peak}");
    }
}

#[test]
fn a_broken_sample_does_not_stay() {
    for variant in Variant::ALL {
        let mut magic = Magic::new(RATE, variant, 1.0);
        let mut bad = vec![f32::NAN, f32::INFINITY, 0.0, 0.0];
        magic.process(&mut bad);
        let mut out = pink(1.0, 0.3);
        run(&mut magic, &mut out);
        assert!(out.iter().all(|x| x.is_finite()), "{variant:?}");
    }
}

#[test]
fn reverb_time_is_as_asked() {
    for variant in Variant::ALL {
        let asked = variant.recipe().room.t60[1];
        let got = t60(RATE, variant);
        println!("{variant:?}: asked {asked} s, measured {got:.2} s");
        assert!(
            (got / asked - 1.0).abs() < 0.2,
            "{variant:?}: {got} for {asked}"
        );
    }
}

#[test]
fn every_rate_sounds_alike() {
    for variant in Variant::ALL {
        let base = t60(RATE, variant);
        let level = |rate: u32| {
            let r = response(rate, variant, 0.5);
            // A click holds less energy per second at a higher rate: compare the sums.
            r.iter().map(|y| y[0] * y[0] + y[1] * y[1]).sum::<f32>()
        };
        for rate in [44_100, 96_000, 192_000] {
            let t = t60(rate, variant);
            let db = 10.0 * (level(rate) / level(RATE)).log10();
            println!("{variant:?} {rate}: {t:.2} s, {db:+.2} dB");
            assert!(
                (t / base - 1.0).abs() < 0.15,
                "{variant:?} {rate}: {t} for {base}"
            );
            assert!(db.abs() < 1.5, "{variant:?} {rate}: {db} dB");
        }
    }
}

/// How far the strongest line of the late tail stands out of its third-octave.
fn ringing(variant: Variant) -> f32 {
    // The part of the tail one hears: from a tenth of the reverb time, about half of it.
    let t60 = variant.recipe().room.t60[1];
    let size = ((RATE as f32 * t60 * 0.5) as usize)
        .next_power_of_two()
        .min(1 << 15);
    let start = (RATE as f32 * t60 * 0.1) as usize;
    let tail = response(RATE, variant, (start + size) as f32 / RATE as f32 + 0.01);
    let mut frame: Vec<f32> = (0..size)
        .map(|n| {
            let window = 0.5 - 0.5 * (2.0 * PI * n as f32 / size as f32).cos();
            tail[start + n][0] * window
        })
        .collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
    let mut bins = fft.make_output_vec();
    fft.process(&mut frame, &mut bins).unwrap();
    let power: Vec<f32> = bins.iter().map(|c| c.norm_sqr()).collect();

    let bin = |hz: f32| (hz * size as f32 / RATE as f32) as usize;
    let third = 2f32.powf(1.0 / 6.0);
    (bin(150.0)..bin(6000.0))
        .map(|i| {
            let near = &power[(i as f32 / third) as usize..(i as f32 * third) as usize];
            let mean = near.iter().sum::<f32>() / near.len() as f32;
            10.0 * (power[i] / mean).log10()
        })
        .fold(0.0, f32::max)
}

#[test]
fn no_single_resonance_rings_out() {
    // Noise-like tails reach about 10 dB over their mean by chance.
    let mut worst = Vec::new();
    for variant in Variant::ALL {
        let db = ringing(variant);
        println!("{variant:?}: strongest line {db:.1} dB over its third-octave");
        worst.push(db);
    }
    assert!(worst.iter().all(|db| *db < 14.0), "{worst:?}");
}

#[test]
fn mono_stays_centred() {
    let input: Vec<f32> = pink(3.0, 0.3)
        .chunks(2)
        .flat_map(|f| [f[0], f[0]])
        .collect();
    for variant in Variant::ALL {
        let out = played(variant, 1.0, &input);
        let side = |c: usize| rms(out.iter().skip(c).step_by(2).copied());
        let db = 20.0 * (side(0) / side(1)).log10();
        println!("{variant:?}: left against right {db:+.2} dB");
        assert!(db.abs() < 1.0, "{variant:?}: {db}");
    }
}

/// The pink noise with its highs or lows taken down, as music of another kind would be.
fn tilted(kind: FilterKind) -> Vec<f32> {
    let mut x = pink(LOUDNESS_S, 0.2);
    Biquad::<2>::with(design(kind, RATE, 500.0, 0.0, 0.707)).run(&mut x);
    x
}

#[test]
fn loudness_stays_on_the_whole_way() {
    let materials = [
        ("pink", pink(LOUDNESS_S, 0.2)),
        ("dull", tilted(FilterKind::LowPass)),
        ("thin", tilted(FilterKind::HighPass)),
    ];
    let mut worst = Vec::new();
    for (material, input) in &materials {
        let dry = lufs(input);
        for variant in Variant::ALL {
            let moved: Vec<f32> = [0.25, 0.5, 0.75, 1.0]
                .iter()
                .map(|a| lufs(&played(variant, *a, input)) - dry)
                .collect();
            println!("{material} {variant:?}: {moved:.2?} LU");
            if moved.iter().any(|lu| lu.abs() > LOUDNESS_LU) {
                worst.push((material, variant));
            }
        }
    }
    assert!(worst.is_empty(), "{worst:?}");
}

/// The largest step between two samples of the left side.
fn step(x: &[f32]) -> f32 {
    x.chunks(2)
        .collect::<Vec<_>>()
        .windows(2)
        .fold(0.0, |max, w| max.max((w[1][0] - w[0][0]).abs()))
}

#[test]
fn turning_and_switching_does_not_click() {
    let sine = |from: usize, frames: usize| -> Vec<f32> {
        (from..from + frames)
            .flat_map(|n| {
                let x = 0.3 * (2.0 * PI * 220.0 * n as f32 / RATE as f32).sin();
                [x, x]
            })
            .collect()
    };
    let wishes = [
        (Variant::Room, 1.0),
        (Variant::Dream, 1.0),
        (Variant::OldRecord, 0.5),
        (Variant::OldRecord, 1.0),
        (Variant::Dream, 1.0),
        (Variant::Dream, 0.0),
        (Variant::Hall, 1.0),
        (Variant::Room, 1.0),
    ];
    let mut magic = Magic::new(RATE, Variant::Hall, 0.0);
    let mut all = Vec::new();
    let part = RATE as usize / 2;
    for (i, (variant, amount)) in wishes.iter().enumerate() {
        magic.set(*variant, *amount);
        let mut buf = sine(i * part, part);
        run(&mut magic, &mut buf);
        all.extend(buf);
    }
    // A second wish while the first still glides.
    for (variant, amount) in wishes {
        magic.set(variant, amount);
        let mut buf = sine(all.len() / 2, RATE as usize / 100);
        run(&mut magic, &mut buf);
        all.extend(buf);
    }
    let worst = step(&all);
    // The loudest the sine gets on the way, about 1, moves this far per sample.
    let peak = all.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    let own = peak * 2.0 * PI * 220.0 / RATE as f32;
    println!("largest step {worst:.4}, sine of the peak {own:.4}");
    assert!(worst < own * 2.0, "{worst} against {own}");
}

#[test]
fn it_rings_only_while_something_is_heard() {
    let mut magic = Magic::new(RATE, Variant::Hall, 0.0);
    let mut buf = pink(0.5, 0.3);
    run(&mut magic, &mut buf);
    assert!(!magic.rings(), "off");

    magic.set(Variant::Hall, 1.0);
    let mut buf = pink(0.5, 0.3);
    run(&mut magic, &mut buf);
    assert!(magic.rings(), "playing");

    // The song is over: the tail rings on, then it rests.
    let silence = |magic: &mut Magic, seconds: f32| {
        run(magic, &mut vec![0.0; (RATE as f32 * seconds) as usize * 2]);
    };
    silence(&mut magic, 0.5);
    assert!(magic.rings(), "tail");
    silence(&mut magic, 4.0);
    assert!(!magic.rings(), "rests");
}

/// Noise of one colour, long enough for the follower to settle on it.
fn coloured(kind: FilterKind, seconds: f32, amp: f32) -> Vec<f32> {
    let mut x = pink(seconds, amp);
    Biquad::<2>::with(design(kind, RATE, 500.0, 0.0, 0.707)).run(&mut x);
    x
}

/// How far `out` is from `input` in loudness between the two times.
fn moved(input: &[f32], out: &[f32], from: f32, to: f32) -> f32 {
    let part =
        |x: &[f32]| lufs(&x[(RATE as f32 * from) as usize * 2..(RATE as f32 * to) as usize * 2]);
    part(out) - part(input)
}

#[test]
fn the_make_up_lets_go_after_loud_music() {
    let colours = [FilterKind::HighPass, FilterKind::LowPass];
    let mut worst = Vec::new();
    for variant in Variant::ALL {
        for (loud, quiet) in [(colours[0], colours[1]), (colours[1], colours[0])] {
            for amp in [0.05, 0.01] {
                let mut input = coloured(loud, 10.0, 0.5);
                input.extend(coloured(quiet, 12.0, amp));
                let off = moved(&input, &played(variant, 1.0, &input), 17.0, 22.0);
                println!("{variant:?} after {loud:?} at {amp}: {off:+.2} LU");
                if off.abs() > 1.0 {
                    worst.push((variant, loud, amp, off));
                }
            }
        }
    }
    assert!(worst.is_empty(), "{worst:?}");
}

#[test]
fn another_variant_does_not_start_with_the_old_make_up() {
    let materials = [FilterKind::HighPass, FilterKind::LowPass];
    let mut worst = Vec::new();
    for material in materials {
        let input = coloured(material, 11.0, 0.2);
        let at = RATE as usize * 10 * 2;
        for old in Variant::ALL {
            for new in Variant::ALL.into_iter().filter(|v| *v != old) {
                let mut out = input.clone();
                let mut magic = Magic::new(RATE, old, 1.0);
                run(&mut magic, &mut out[..at]);
                magic.set(new, 1.0);
                run(&mut magic, &mut out[at..]);
                let off = moved(&input, &out, 10.0, 11.0);
                if off.abs() > 3.0 {
                    worst.push((material, old, new, off));
                }
            }
        }
    }
    assert!(worst.is_empty(), "{worst:?}");
}

#[test]
fn a_huge_sample_does_not_stay() {
    for variant in Variant::ALL {
        let mut magic = Magic::new(RATE, variant, 1.0);
        let mut bad = vec![1e20, -1e30, 0.0, 0.0];
        magic.process(&mut bad);
        let mut out = pink(1.0, 0.3);
        run(&mut magic, &mut out);
        assert!(out.iter().all(|x| x.is_finite()), "{variant:?}");
    }
}

/// Cost per block: `cargo test --release -p klang-dsp magic::tests::cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn cost() {
    for rate in [48_000u32, 192_000] {
        for variant in Variant::ALL {
            let input = pink(20.0 * rate as f32 / RATE as f32, 0.3);
            let mut magic = Magic::new(rate, variant, 1.0);
            let mut buf = input.clone();
            let start = std::time::Instant::now();
            run(&mut magic, &mut buf);
            let took = start.elapsed().as_secs_f64();
            let audio = (input.len() / 2) as f64 / rate as f64;
            let block = took / (input.len() as f64 / 2.0 / BLOCK as f64) * 1e6;
            println!(
                "{rate} {variant:?}: {:.2} % of a core, {block:.1} µs per {BLOCK} frames",
                took / audio * 100.0
            );
        }
    }
}
