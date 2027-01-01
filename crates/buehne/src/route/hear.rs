//! How full the song is at each sample, measured against itself, and where it is silent.

use super::curve::{blur, mix};
use super::{Course, LOUD_RATE, STEP};

/// A song whose loudest value is below this is silent all along.
const SILENT: f32 = 0.005;
/// The least dynamic range a song is measured by, in dB: a flat song stays flat.
const MIN_SPAN: f64 = 14.0;
/// Quiet is this full or less, and this far below the loud parts, in dB.
const QUIET: f64 = 0.35;
const QUIET_DB: f64 = 13.0;
/// Seconds the level is smoothed over.
const EAR: f64 = 0.8;
/// Seconds a part of a song is smoothed over.
const PART: f64 = 5.0;
/// The shortest song that is planned, in seconds.
const SHORTEST: f64 = 1.0;

/// A song whose parts differ by this much or more brings its own variety.
const VARIED: f64 = 0.4;

pub struct Heard {
    /// One a `STEP`, 0..1.
    pub full: Vec<f64>,
    /// 1 where the song is the same all along, 0 where it changes enough.
    pub flat: f64,
    pub quiet: Vec<bool>,
    pub seconds: f64,
}

pub fn hear(course: &Course) -> Heard {
    let seconds = (course.loud.len() as f64 / LOUD_RATE).max(SHORTEST);
    let count = (seconds / STEP) as usize + 1;
    let loudest = course.loud.iter().copied().fold(0.0, f32::max);
    if loudest < SILENT {
        return Heard {
            full: vec![0.0; count],
            flat: 1.0,
            quiet: vec![true; count],
            seconds,
        };
    }

    let level = |i: usize| {
        let x = (i as f64 * STEP * LOUD_RATE - 0.5).clamp(0.0, course.loud.len() as f64 - 1.0);
        let (a, b) = (x.floor() as usize, x.ceil() as usize);
        let value = mix(
            f64::from(course.loud[a]),
            f64::from(course.loud[b]),
            x.fract(),
        );
        20.0 * (value / f64::from(loudest) + 1e-4).log10()
    };
    let db: Vec<f64> = (0..count).map(level).collect();
    let db = blur(&db, EAR, STEP);

    let mut sorted = db.clone();
    sorted.sort_by(f64::total_cmp);
    let at = |share: f64| sorted[((sorted.len() - 1) as f64 * share) as usize];
    let (low, high) = (at(0.08), at(0.98));
    let span = (high - low).max(MIN_SPAN);
    let full: Vec<f64> = db
        .iter()
        .map(|d| ((d - (high - span)) / span).clamp(0.0, 1.0))
        .collect();
    let quiet = full
        .iter()
        .zip(&db)
        .map(|(f, d)| *f < QUIET && *d < high - QUIET_DB)
        .collect();
    let mut parts = blur(&full, PART, STEP);
    parts.sort_by(f64::total_cmp);
    let of = |share: f64| parts[((parts.len() - 1) as f64 * share) as usize];
    let flat = 1.0 - ((of(0.9) - of(0.1)) / VARIED).min(1.0);
    Heard {
        full,
        flat,
        quiet,
        seconds,
    }
}
