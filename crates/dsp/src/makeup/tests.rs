use std::f32::consts::{PI, TAU};

use super::*;
use crate::chain::Chain;
use crate::db;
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

const SPECTRA: [(&str, Tilt); 4] = [
    ("pink", |_| 0.0),
    ("dull", |hz| -1.5 * (hz / 250.0).log2().max(0.0)),
    ("bright", |hz| (hz / 1000.0).log2()),
    ("bass", |hz| if hz < 150.0 { 8.0 } else { 0.0 }),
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
