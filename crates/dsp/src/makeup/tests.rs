use std::f32::consts::{PI, TAU};

use super::*;
use crate::chain::Chain;
use crate::db;
use crate::eq::response_db;
use crate::layout::Layout;
use crate::loudness::Meter;
use crate::settings::{Band, EqSettings, FilterKind, Hearing};

const RATE: u32 = 48_000;

/// Apart in loudness at most.
const SAME_LU: f32 = 1.0;

/// Where a spectrum of the tests begins and ends, and its tones per octave.
const LOWEST_HZ: f32 = 40.0;
const HIGHEST_HZ: f32 = 16_000.0;
const TONES_PER_OCTAVE: f32 = 6.0;

/// Peak of the test signals: room for the boosts below the ceiling.
const PEAK: f32 = 0.2;

/// dB of a tone at `hz` against pink noise.
type Tilt = fn(f32) -> f32;

/// About the mean of recordings, and brighter, darker and bassier than that.
const SPECTRA: [(&str, Tilt); 4] = [
    ("mean", |hz| -4.0 * (hz / 1000.0).log2().max(0.0)),
    ("bright", |hz| -3.0 * (hz / 1000.0).log2().max(0.0)),
    ("dull", |hz| -5.0 * (hz / 1000.0).log2().max(0.0)),
    ("bass", |hz| {
        let bass = if hz < 100.0 { 3.0 } else { 0.0 };
        bass - 4.0 * (hz / 1000.0).log2().max(0.0)
    }),
];

fn music(tilt: Tilt) -> Vec<f32> {
    let tones = ((HIGHEST_HZ / LOWEST_HZ).log2() * TONES_PER_OCTAVE) as usize;
    let mut mono = vec![0.0; RATE as usize * 2];
    for tone in 0..tones {
        let hz = LOWEST_HZ * 2f32.powf(tone as f32 / TONES_PER_OCTAVE);
        // Phases apart, so the tones do not peak together.
        let phase = PI * (tone * tone) as f32 / tones as f32;
        for (n, x) in mono.iter_mut().enumerate() {
            *x += db(tilt(hz)) * (TAU * hz * n as f32 / RATE as f32 + phase).sin();
        }
    }
    let peak = mono.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    mono.iter()
        .flat_map(|x| {
            let x = x * PEAK / peak;
            [x, x]
        })
        .collect()
}

fn band(kind: FilterKind, hz: f32, gain_db: f32, q: f32) -> Band {
    Band {
        kind,
        hz,
        gain_db,
        q,
    }
}

/// Invented profiles, each preamp as large as its highest boost.
fn profiles() -> Vec<(&'static str, f32, Vec<Band>)> {
    use FilterKind::{HighShelf, LowShelf, Peak};

    vec![
        (
            "over-ear",
            -6.2,
            vec![
                band(LowShelf, 105.0, 5.5, 0.7),
                band(Peak, 200.0, -3.0, 1.0),
                band(Peak, 1500.0, 2.0, 1.5),
                band(Peak, 3200.0, 3.0, 2.0),
                band(Peak, 6000.0, -4.0, 3.0),
                band(HighShelf, 10_000.0, -2.0, 0.7),
            ],
        ),
        (
            "bass cut",
            -4.5,
            vec![
                band(LowShelf, 105.0, -3.0, 0.7),
                band(Peak, 3000.0, 4.0, 1.2),
                band(HighShelf, 8000.0, 2.0, 0.7),
            ],
        ),
        (
            "in-ear",
            -5.5,
            vec![
                band(LowShelf, 105.0, 4.0, 0.7),
                band(Peak, 1300.0, -2.0, 1.0),
                band(Peak, 5000.0, 5.0, 2.0),
                band(Peak, 8000.0, -6.0, 4.0),
            ],
        ),
        (
            "mild",
            -2.0,
            vec![band(Peak, 100.0, 2.0, 1.0), band(Peak, 4000.0, -3.0, 1.0)],
        ),
    ]
}

fn curved(preamp_db: f32, bands: &[Band]) -> DspSettings {
    let mut s = DspSettings {
        hearing: Hearing::Headphones,
        ..DspSettings::default()
    };
    s.headphone_curve.filters = EqSettings {
        enabled: true,
        bands: bands.to_vec(),
    };
    s.headphone_curve.preamp_db = preamp_db;
    s
}

#[derive(Clone, Copy)]
enum Way {
    Flat,
    Ears,
}

fn played(s: &DspSettings, signal: &[f32], way: Way) -> Vec<f32> {
    let mut chain = Chain::new(RATE, Layout::Stereo, s);
    let (mut input, mut ears) = match way {
        Way::Flat => (signal.to_vec(), Vec::new()),
        Way::Ears => (vec![0.0; signal.len()], signal.to_vec()),
    };
    let mut out = vec![0.0; signal.len()];
    chain.shape(&mut input, &mut ears);
    let _ = chain.finish(&mut input, &ears, &mut out);
    out
}

fn lufs(signal: &[f32]) -> f32 {
    let mut meter = Meter::new(RATE);
    meter.feed(signal);
    meter.integrated()
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0f32, |peak, x| peak.max(x.abs()))
}

#[test]
fn a_curve_sounds_as_loud_as_none() {
    let mut off = Vec::new();
    for (spectrum, tilt) in SPECTRA {
        let signal = music(tilt);
        let mut flat = curved(0.0, &[]);
        flat.headphone_curve.filters.enabled = false;
        for way in [Way::Flat, Way::Ears] {
            let without = lufs(&played(&flat, &signal, way));
            for (name, preamp_db, bands) in profiles() {
                let s = curved(preamp_db, &bands);
                let apart = lufs(&played(&s, &signal, way)) - without;
                if apart.abs() > SAME_LU {
                    off.push(format!("{name}, {spectrum}: {apart:.1} LU"));
                }
            }
        }
    }
    assert!(off.is_empty(), "{off:?}");
}

#[test]
fn a_loud_song_stays_under_the_ceiling() {
    let signal: Vec<f32> = music(|_| 0.0).iter().map(|x| x / PEAK).collect();
    for (name, preamp_db, bands) in profiles() {
        let s = curved(preamp_db, &bands);
        assert!(makeup_db(&s, RATE) > 0.0, "{name}");
        assert!(
            peak(&played(&s, &signal, Way::Flat)) <= db(s.limiter.ceiling_db),
            "{name}"
        );
    }
}

/// Nothing catches the peaks: only as far as there is room below full scale.
#[test]
fn without_the_limiter_only_the_room_is_used() {
    use FilterKind::Peak;

    let boost = [band(Peak, 1000.0, 6.0, 1.0), band(Peak, 100.0, -9.0, 4.0)];

    // The preamp takes all the room there is.
    let mut s = curved(-6.0, &boost);
    assert!(makeup_db(&s, RATE) > 1.0);
    s.limiter.enabled = false;
    assert!(makeup_db(&s, RATE).abs() < 0.05, "{}", makeup_db(&s, RATE));

    // 2 dB to spare.
    s.headphone_curve.preamp_db = -8.0;
    assert!((makeup_db(&s, RATE) - 2.0).abs() < 0.05);

    // The equalizer takes the room too.
    s.eq = EqSettings {
        enabled: true,
        bands: vec![band(Peak, 1000.0, 1.5, 1.0)],
    };
    assert!((makeup_db(&s, RATE) - 0.5).abs() < 0.05);
}

/// A curve that makes louder is turned down, limiter or not.
#[test]
fn a_curve_that_is_louder_is_turned_down() {
    let mut s = curved(0.0, &[band(FilterKind::Peak, 1000.0, 6.0, 0.5)]);
    let made = makeup_db(&s, RATE);
    assert!(made < -1.0, "{made}");
    s.limiter.enabled = false;
    assert_eq!(makeup_db(&s, RATE), made);
}

#[test]
fn nothing_is_made_up_where_no_curve_is_heard() {
    let mut s = curved(-6.0, &profiles()[0].2);
    s.hearing = Hearing::Speakers;
    assert_eq!(makeup_db(&s, RATE), 0.0);
    s.hearing = Hearing::Headphones;
    s.headphone_curve.filters.enabled = false;
    assert_eq!(makeup_db(&s, RATE), 0.0);
}

/// Profiles far beyond the rest would keep the limiter at work all through loud music.
#[test]
fn no_more_than_the_most_is_made_up() {
    let s = curved(-16.0, &[band(FilterKind::Peak, 8000.0, 6.0, 4.0)]);
    assert_eq!(makeup_db(&s, RATE), 10.0);
}

/// The coarse grid against one four times as fine, narrow bands among them.
#[test]
fn the_grid_is_fine_enough() {
    use FilterKind::{LowShelf, Peak};

    let mut narrow = profiles();
    narrow.push((
        "narrow",
        -8.0,
        vec![
            band(Peak, 55.0, 8.0, 10.0),
            band(Peak, 1830.0, -9.0, 10.0),
            band(Peak, 5230.0, 8.0, 10.0),
            band(LowShelf, 45.0, 6.0, 1.4),
        ],
    ));

    for (name, _, bands) in narrow {
        let s = curved(-8.0, &bands);
        let heard = &s.headphone_curve.filters;
        let (mut with, mut without) = (0.0, 0.0);
        let points = (HIGHEST_HZ / LOWEST_HZ).log2() * 96.0;
        for i in 0..=points as usize {
            let hz = LOWEST_HZ * (i as f32 / 96.0).exp2();
            let fall = 4.0 * (hz / 1000.0).log2().max(0.0);
            let power = db(-2.0 * fall) * k_power(hz);
            without += power;
            with += power * db(response_db(heard, RATE, &[hz])[0]).powi(2);
        }
        let wanted = (8.0 - 10.0 * (with / without).log10()).min(10.0);
        let made = makeup_db(&s, RATE);
        assert!((made - wanted).abs() < 0.1, "{name}: {made}, {wanted}");
    }
}

/// The power the K-weighting leaves of a tone at `hz`.
fn k_power(hz: f32) -> f32 {
    let mut chain = crate::loudness::Weighting::new(RATE);
    let frames = RATE as usize / 2;
    let mut sum = 0.0;
    for n in 0..frames {
        let x = (TAU * hz * n as f32 / RATE as f32).sin();
        let power = chain.power([x, x]);
        // Once it has settled.
        if n >= frames / 2 {
            sum += power;
        }
    }
    sum / (frames / 2) as f32
}

/// By how much `peak_db` may miss the highest gain.
const MISSED_DB: f32 = 0.1;

/// The highest gain of `bands` on a grid far finer than the one looked at.
fn true_peak_db(bands: &[Band], rate: u32) -> f32 {
    let all = EqSettings {
        enabled: true,
        bands: bands.to_vec(),
    };
    let (low, top) = (20.0, rate as f32 * 0.49);
    let points = ((top / low).log2() * 400.0) as usize;
    let mut hz: Vec<f32> = (0..=points)
        .map(|i| low * (i as f32 / 400.0).exp2())
        .collect();
    hz.push(top);
    response_db(&all, rate, &hz)
        .into_iter()
        .fold(f32::MIN, f32::max)
}

/// Fixed random curves, up to ten bands of any kind that has a gain, Q up to 10.
fn random_bands(seed: &mut u64) -> Vec<Band> {
    let mut next = move || {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (*seed >> 40) as f32 / (1u64 << 24) as f32
    };
    let count = 1 + (next() * 10.0) as usize;
    (0..count)
        .map(|_| {
            let kind = match (next() * 5.0) as usize {
                0 => FilterKind::LowShelf,
                1 => FilterKind::HighShelf,
                _ => FilterKind::Peak,
            };
            let hz = 20.0 * 1000f32.powf(next());
            band(
                kind,
                hz,
                next() * 24.0 - 12.0,
                0.3 * (10.0f32 / 0.3).powf(next()),
            )
        })
        .collect()
}

#[test]
fn no_peak_is_missed() {
    use FilterKind::{HighShelf, Peak};

    let mut cases = vec![
        // The f32 coefficients move the peak beside the band's frequency.
        (192_000, vec![band(Peak, 32.0, 8.0, 8.0)]),
        // Highest at the very top.
        (
            44_100,
            vec![
                band(HighShelf, 6000.0, 5.0, 0.8),
                band(Peak, 12_000.0, -8.0, 0.7),
            ],
        ),
    ];
    let mut seed = 1;
    for i in 0..400 {
        let rate = [44_100, 48_000, 96_000, 192_000][i % 4];
        cases.push((rate, random_bands(&mut seed)));
    }

    let mut missed = Vec::new();
    for (i, (rate, bands)) in cases.iter().enumerate() {
        let (curve, eq) = bands.split_at(bands.len().div_ceil(2));
        let by = true_peak_db(bands, *rate) - peak_db(curve, eq, *rate);
        if by > MISSED_DB {
            missed.push((i, *rate, by));
        }
    }
    let worst = missed.iter().map(|m| m.2).fold(0.0, f32::max);
    assert!(
        missed.is_empty(),
        "{} missed, {worst} dB at worst: {:?}",
        missed.len(),
        &missed[..missed.len().min(8)]
    );
}
