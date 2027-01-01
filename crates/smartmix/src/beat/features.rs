//! What each tracked beat sounds like, for finding where bars start.
//!
//! ```text
//!            beat k-2   beat k-1  | beat k    beat k+1
//! Chord      notes of these two  vs  notes of these two      (upper notes)
//! Bass       lowest notes before vs  after
//! Sound      loudness of three bands, the bar before vs the bar after
//! Kick       onset strength of the bass on the beat
//! Snare      loudness of the high band as the beat begins, against the song's
//! Loud       level of the bass as the beat begins
//! ```

use super::chroma::{BASS_NOTES, CHORD_NOTES, PITCH_CLASSES, notes};
use super::envelope::Envelope;
use super::peaks::peak_near;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    Kick,
    Snare,
    Chord,
    Bass,
    Sound,
    Loud,
}

pub(crate) const KINDS: usize = 6;
/// Share of a beat its own loudness is taken from.
const ATTACK_SHARE: f64 = 0.3;
/// Accent lookup window around a beat, as a share of the period.
const ACCENT_SHARE: f64 = 0.1;
/// Beats of harmony compared on each side of a beat.
const HARMONY_BEATS: usize = 2;
/// Beats of loudness compared on each side of a beat.
const SOUND_BEATS: usize = 4;
/// Share of a beat the chord is heard in: a chord pushed an eighth early stays out of the
/// beat before.
const CHORD_SHARE: f64 = 0.5;
const BANDS: usize = 3;
/// A beat's high band this many times the song's says no more.
const MOST_HIGH: f32 = 3.;
/// Loudness of silence, so the log stays finite.
const FLOOR: f32 = 1e-7;
/// A beat with every band below this log loudness (about -60 dBFS) is silent.
const SILENT: f32 = -7.;
/// A change of the sound beyond this says no more: a break's edge must not outweigh
/// every other beat.
const MOST_NOVEL: f32 = 2.;

pub(crate) struct Features {
    /// One value per tracked beat and kind.
    pub values: [Vec<f32>; KINDS],
    /// Which beats have anything to hear.
    pub sounding: Vec<bool>,
}

/// Onset strength at each tracked beat; 0 where there is none.
fn accents(band: &[f32], frames: &[f64], period: f64) -> Vec<f32> {
    let half = (period * ACCENT_SHARE).max(2.0);
    frames
        .iter()
        .map(|&f| peak_near(band, f, half).map_or(0.0, |(_, v)| v))
        .collect()
}

fn cosine(a: &[f32; PITCH_CLASSES], b: &[f32; PITCH_CLASSES]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norms =
        a.iter().map(|x| x * x).sum::<f32>().sqrt() * b.iter().map(|y| y * y).sum::<f32>().sqrt();
    if norms <= f32::EPSILON {
        return 1.0;
    }
    dot / norms
}

/// How much the notes of `beats` change at each of them.
fn change(beats: &[[f32; PITCH_CLASSES]]) -> Vec<f32> {
    let sum = |range: &[[f32; PITCH_CLASSES]]| {
        let mut out = [0.; PITCH_CLASSES];
        for beat in range {
            out.iter_mut().zip(beat).for_each(|(o, v)| *o += v);
        }
        out
    };
    (0..beats.len())
        .map(|k| {
            if k < HARMONY_BEATS || k + HARMONY_BEATS > beats.len() {
                return 0.;
            }
            let before = sum(&beats[k - HARMONY_BEATS..k]);
            let after = sum(&beats[k..k + HARMONY_BEATS]);
            1. - cosine(&before, &after)
        })
        .collect()
}

/// How much the loudness of the bands changes at each beat.
fn novelty(levels: &[[f32; BANDS]]) -> Vec<f32> {
    let mean = |range: &[[f32; BANDS]], band: usize| {
        range.iter().map(|l| l[band]).sum::<f32>() / range.len() as f32
    };
    (0..levels.len())
        .map(|k| {
            if k < SOUND_BEATS || k + SOUND_BEATS > levels.len() {
                return 0.;
            }
            let (before, after) = (&levels[k - SOUND_BEATS..k], &levels[k..k + SOUND_BEATS]);
            (0..BANDS)
                .map(|band| (mean(after, band) - mean(before, band)).abs())
                .sum::<f32>()
                .min(MOST_NOVEL)
        })
        .collect()
}

/// The loudness of what is above the bass and middle, between two samples.
fn high(env: &Envelope, from: usize, to: usize) -> f32 {
    let pairs = env.samples[from..to].iter().zip(&env.below_high[from..to]);
    let power = pairs.map(|(all, low)| (all - low).powi(2)).sum::<f32>();
    (power / (to - from).max(1) as f32).sqrt()
}

/// Where each beat starts and ends, in samples; the last one as long as the one before.
fn spans(env: &Envelope, frames: &[f64]) -> Vec<(usize, usize)> {
    let at = |frame: f64| ((frame.max(0.) * env.hop as f64) as usize).min(env.samples.len());
    let last = frames[frames.len() - 1] - frames[frames.len() - 2];
    let ends = frames
        .iter()
        .skip(1)
        .copied()
        .chain([frames[frames.len() - 1] + last]);
    frames
        .iter()
        .zip(ends)
        .map(|(&from, to)| (at(from), at(to)))
        .collect()
}

/// The log loudness of the bass, middle and high band between two samples.
fn levels(env: &Envelope, from: usize, to: usize) -> [f32; BANDS] {
    let power = |x: &[f32]| x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32;
    let (bass, below_high, full) = (
        &env.low[from..to],
        &env.below_high[from..to],
        &env.samples[from..to],
    );
    let (low, mid, all) = (power(bass), power(below_high), power(full));
    [low, (mid - low).max(0.), (all - mid).max(0.)].map(|p| (p.sqrt() + FLOOR).ln().max(-9.))
}

impl Features {
    /// Of beats at `frames`, at least two of them.
    pub(crate) fn of(env: &Envelope, frames: &[f64], period: f64) -> Features {
        let spans = spans(env, frames);
        let rate = env.sample_rate;
        let chords: Vec<_> = spans
            .iter()
            .map(|&(from, to)| {
                let heard = from + ((to - from) as f64 * CHORD_SHARE) as usize;
                notes(&env.samples[from..heard], rate, CHORD_NOTES)
            })
            .collect();
        let bass: Vec<_> = spans
            .iter()
            .map(|&(from, to)| notes(&env.samples[from..to], rate, BASS_NOTES))
            .collect();
        let sound: Vec<_> = spans
            .iter()
            .map(|&(from, to)| levels(env, from, to))
            .collect();
        let sounding = sound
            .iter()
            .map(|l| l.iter().any(|&v| v > SILENT))
            .collect();
        let attack = |&(from, to): &(usize, usize)| {
            (from, from + ((to - from) as f64 * ATTACK_SHARE) as usize)
        };
        let loud = spans
            .iter()
            .map(attack)
            .map(|(from, to)| levels(env, from, to)[0])
            .collect();
        let usual = high(env, 0, env.samples.len()).max(FLOOR);
        let snare = spans
            .iter()
            .map(attack)
            .map(|(from, to)| (high(env, from, to) / usual).min(MOST_HIGH))
            .collect();

        Features {
            values: [
                accents(&env.bass, frames, period),
                snare,
                change(&chords),
                change(&bass),
                novelty(&sound),
                loud,
            ],
            sounding,
        }
    }
}
