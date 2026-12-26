//! The course of a song over seconds: a calm part, a build, the drop.
//!
//! ```text
//!  loudness, onsets per second ─┬─► calm   less of either than of late
//!  onsets, highs: now vs before ┴─► build  both climb
//!  bass back, after a build or silence ──► drop, once
//! ```

use super::onset::RANGES;
use super::{BANDS, Sound, follow};

/// Seconds of music before the course is judged: a song's start is no build.
const WARMUP: f32 = 4.0;
/// The loudness and density compared for calm, in s.
const NOW: f32 = 1.5;
/// The loudest and the densest of late fade over this long, in s.
const LATE: f32 = 60.0;
/// This much below the loudest (about 14 dB) is wholly calm.
const CALM_SPAN: f32 = 0.2;
/// What counts as loudest at least, so hiss is calm.
const LOUD_LEAST: f32 = 0.2;
/// What the onsets' mean counts as dense at least.
const DENSE_LEAST: f32 = 0.1;
/// How much of calm comes from the hits having gone.
const SPARSE_SHARE: f32 = 0.7;

/// Now and before, for build, in s.
const NEAR: f32 = 1.5;
const BEFORE: f32 = 6.0;
/// Climbs below this are the music's own unrest, highs and density.
const SLACK: [f32; 2] = [0.03, 0.05];
/// A climb this far above the slack is a full build, highs and density.
const CLIMB: [f32; 2] = [0.15, 0.2];

/// The bass is in from this share of its strongest of late ...
const BASS_IN: f32 = 0.8;
/// ... which is at least this.
const BASS_LEAST: f32 = 0.25;
const BASS_FADES: f32 = 30.0;
/// Below this share of the loudest it is silent.
const SILENT: f32 = 0.4;
/// A drop needs this long a silence, or a build and a break of the bass, in s.
const SILENCE: f32 = 1.5;
const BREAK: f32 = 0.8;
/// How high the build must have been, and how long that is remembered, in s.
const BUILT: f32 = 0.5;
const TENSION_FADES: f32 = 3.0;
/// How a drop fades, in s.
const DROP_FADES: f32 = 0.6;

pub(super) struct Course {
    /// Seconds of music heard.
    age: f32,
    /// Loudness (mean of the bands) and density (mean of the onsets) now, and their most.
    loud: f32,
    loudest: f32,
    dense: f32,
    densest: f32,
    /// Highs and density, near and before.
    near: [f32; 2],
    before: [f32; 2],
    /// The strongest bass of late, and seconds since it was in.
    bass: f32,
    away: f32,
    silent: f32,
    tension: f32,
}

impl Default for Course {
    fn default() -> Self {
        Self {
            age: 0.0,
            loud: 0.0,
            loudest: LOUD_LEAST,
            dense: 0.0,
            densest: DENSE_LEAST,
            near: [0.0; 2],
            before: [0.0; 2],
            bass: BASS_LEAST,
            away: 0.0,
            silent: 0.0,
            tension: 0.0,
        }
    }
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len() as f32
}

impl Course {
    /// Music runs: `bands` are heard `seconds` after the last, `sound.onset` is set.
    pub(super) fn hear(&mut self, bands: &[f32; BANDS], seconds: f32, sound: &mut Sound) {
        self.age += seconds;
        self.drop_in(bands, seconds, &mut sound.drop);
        let calm = self.calm(bands, &sound.onset, seconds);
        follow(&mut sound.calm, calm, seconds, 0.8, 0.4);
        let build = self.build(bands, &sound.onset, seconds, sound.drop);
        follow(&mut sound.build, build, seconds, 0.5, 1.0);
        self.tension = sound
            .build
            .max(self.tension * (-seconds / TENSION_FADES).exp());
    }

    /// Nothing runs: all sinks, what was learned stays for when it goes on.
    pub(super) fn rest(seconds: f32, sound: &mut Sound) {
        for value in [&mut sound.calm, &mut sound.build, &mut sound.drop] {
            follow(value, 0.0, seconds, 0.3, 0.3);
        }
    }

    fn calm(&mut self, bands: &[f32; BANDS], onsets: &[f32; 3], seconds: f32) -> f32 {
        let fade = (-seconds / LATE).exp();
        follow(&mut self.loud, mean(bands), seconds, NOW, NOW);
        follow(&mut self.dense, mean(onsets), seconds, NOW, NOW);
        self.loudest = self.loud.max(self.loudest * fade).max(LOUD_LEAST);
        self.densest = self.dense.max(self.densest * fade).max(DENSE_LEAST);

        let quiet = (self.loudest - self.loud) / CALM_SPAN;
        let sparse = 1.0 - self.dense / self.densest;
        (quiet.max(0.0) + SPARSE_SHARE * sparse).clamp(0.0, 1.0)
    }

    fn build(&mut self, bands: &[f32; BANDS], onsets: &[f32; 3], seconds: f32, drop: f32) -> f32 {
        let now = [mean(&bands[RANGES[2].clone()]), mean(onsets)];
        let mut climb = 0.0;
        for i in 0..2 {
            follow(&mut self.near[i], now[i], seconds, NEAR, NEAR);
            follow(&mut self.before[i], now[i], seconds, BEFORE, BEFORE);
            // At the start and at a drop the new level is where to climb from.
            if self.age < WARMUP || drop > 0.2 {
                self.before[i] = self.near[i];
            }
            climb += (self.near[i] - self.before[i] - SLACK[i]).max(0.0) / CLIMB[i];
        }
        climb.min(1.0)
    }

    fn drop_in(&mut self, bands: &[f32; BANDS], seconds: f32, drop: &mut f32) {
        *drop *= (-seconds / DROP_FADES).exp();

        let bass = mean(&bands[RANGES[0].clone()]);
        self.bass = bass
            .max(self.bass * (-seconds / BASS_FADES).exp())
            .max(BASS_LEAST);
        let back = bass >= self.bass * BASS_IN;
        let built = self.tension >= BUILT && self.away >= BREAK;
        if back && self.age >= WARMUP && (built || self.silent >= SILENCE) {
            *drop = 1.0;
            self.tension = 0.0;
            self.silent = 0.0;
        }

        self.away = if back { 0.0 } else { self.away + seconds };
        let faint = mean(bands) < self.loudest * SILENT;
        self.silent = if faint { self.silent + seconds } else { 0.0 };
    }
}
