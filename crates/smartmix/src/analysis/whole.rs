//! The bars of a whole song, for pictures that show them.
//!
//! ```text
//! whole song -> trim silence -> beat::analyze over all of it -> trust judgement
//!            -> steadied downbeats -> each bar's loudness
//!
//!   music  |    |    |    |    |  |        the last bar ends with the music;
//!   bars   1    2    3    4    5           a shorter stub joins the one before
//! ```

use serde::{Deserialize, Serialize};

use super::{ANALYSIS_SECONDS, Clip, Doubt, Untrusted, bar_loudness, doubt, music_span, unsure};
use crate::beat::{self, CHROMA_BLOCK, chroma_blocks, chroma_sum};
use crate::grid;
use crate::key::{self, Key};
use crate::record::EndBeats;

/// What is left after the last downbeat is a bar from this share of one on.
const LAST_BAR_MIN: f64 = 0.5;

/// Each key is that of a stretch as long as the one an end's key is heard in, so it is as
/// sure; one every few seconds.
const KEY_WINDOW_S: f64 = ANALYSIS_SECONDS;
const KEY_STEP_S: f64 = 10.;

/// The keys of the stretches of `clip`, the last one reaching its end.
fn keys(clip: &Clip) -> Vec<Option<Key>> {
    let blocks = chroma_blocks(&clip.mono, clip.rate as f32);
    let block_s = CHROMA_BLOCK as f64 / f64::from(clip.rate);
    let block_at = |second: f64| ((second / block_s) as usize).min(blocks.len());
    let beyond = clip.mono.len() as f64 / f64::from(clip.rate) - KEY_WINDOW_S;
    let last = (beyond / KEY_STEP_S).ceil().max(0.) as usize;

    (0..=last)
        .map(|at| {
            let from = at as f64 * KEY_STEP_S;
            let stretch = block_at(from)..block_at(from + KEY_WINDOW_S);
            key::of(&chroma_sum(&blocks[stretch]))
        })
        .collect()
}

/// The bar grid of a whole song. No field has a default: a kept file that lost its end must
/// not read as one without doubts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongBeats {
    pub bpm: f32,
    pub confidence: f32,
    /// Seconds into the track where each bar begins, ascending.
    pub downbeats: Vec<f64>,
    /// RMS in dBFS of each bar, one per downbeat.
    pub loudness_db: Vec<f32>,
    /// Indices into `downbeats`, ascending: the count slipped around there, or seems to.
    /// A beat, no bar start to go by.
    pub doubted: Vec<usize>,
    /// The key of each stretch of the song, one every few seconds from its start.
    pub keys: Vec<Option<Key>>,
}

impl SongBeats {
    /// Whether the first bar line at or after `second` is no bar start to go by.
    pub fn doubts(&self, second: f64) -> bool {
        let next = self.downbeats.partition_point(|&at| at < second);
        self.doubted.contains(&next)
    }

    /// The key around the song's `second`.
    pub(crate) fn key_at(&self, second: f64) -> Option<Key> {
        let nearest = ((second - KEY_WINDOW_S / 2.) / KEY_STEP_S).round().max(0.);
        let at = (nearest as usize).min(self.keys.len().checked_sub(1)?);
        self.keys[at]
    }
}

/// What [`heard`] can tell of a whole song.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Bars(SongBeats),
    /// The beats are sure, which of them is a bar's first is not.
    Beats(SongBeats),
}

/// The bars of the whole track `clip` holds, trusted as a mix's grid is (`tempo_tag` as
/// for `analyse`). The tracker runs over all of it, so a break keeps the count.
pub fn whole(clip: &Clip, tempo_tag: Option<f32>) -> Result<SongBeats, Untrusted> {
    match heard(clip, tempo_tag)? {
        Heard::Bars(beats) => Ok(beats),
        Heard::Beats(beats) => Err(Untrusted::Unsure {
            bpm: beats.bpm,
            confidence: beats.confidence,
            why: Doubt::One,
        }),
    }
}

/// As [`whole`], but the beats are handed out where only the bars are unsure.
pub fn heard(clip: &Clip, tempo_tag: Option<f32>) -> Result<Heard, Untrusted> {
    let span = music_span(&clip.mono, clip.rate).ok_or(Untrusted::NoBeat)?;
    let seconds = |sample: usize| clip.start + sample as f64 / clip.rate as f64;
    let found = beat::analyze(&clip.mono[span.clone()], clip.rate, beat::Edge::Start)
        .ok_or(Untrusted::NoBeat)?;

    let origin = seconds(span.start);
    let beats = EndBeats {
        bpm: found.bpm,
        confidence: found.confidence,
        residual_ms: found.residual_ms,
        downbeat_confidence: found.downbeat_confidence,
        key: None,
        downbeats: found.downbeats.iter().map(|t| origin + t).collect(),
        loudness_db: vec![],
    };
    let too_few = (beats.downbeats.len() < 2).then_some(Doubt::Meter);
    let doubted = doubt(&beats, tempo_tag).or(too_few);
    let kind = match doubted {
        None => Heard::Bars,
        // `doubt` asks the tempo first: here the beats are sure.
        Some(Doubt::One) if too_few.is_none() => Heard::Beats,
        Some(why) => return Err(unsure(&beats, why)),
    };

    let mut edges = grid::steady(&beats);
    let end = seconds(span.end);
    let bar = (edges[edges.len() - 1] - edges[0]) / (edges.len() - 1) as f64;
    if end - edges[edges.len() - 1] < bar * LAST_BAR_MIN {
        edges.pop();
    }
    edges.push(end);
    let loudness_db = bar_loudness(clip, &edges);
    edges.pop();
    let doubted = found.doubted.into_iter().filter(|&i| i < edges.len());

    Ok(kind(SongBeats {
        doubted: doubted.collect(),
        bpm: beats.bpm,
        confidence: beats.confidence,
        downbeats: edges,
        loudness_db,
        keys: keys(clip),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::tests::{RATE, add_snares, clicks};

    const SECONDS: f32 = 240.;
    const BPM: f32 = 124.;
    /// How far a downbeat may sit from the true one, in seconds.
    const TOLERANCE: f64 = 0.04;

    fn song() -> Vec<f32> {
        let mut mono = clicks(BPM, SECONDS, 0.);
        add_snares(&mut mono, BPM);
        mono
    }

    fn clip(mono: Vec<f32>) -> Clip {
        Clip {
            mono,
            rate: RATE,
            start: 0.,
        }
    }

    /// Every downbeat on a true one, each a bar after the one before, over the whole song.
    fn check(beats: &SongBeats) {
        let bar = 4. * 60. / BPM as f64;
        for &at in &beats.downbeats {
            let off = (at - (at / bar).round() * bar).abs();
            assert!(off < TOLERANCE, "{at:.3} is {off:.3} s off");
        }
        for pair in beats.downbeats.windows(2) {
            let gap = pair[1] - pair[0];
            assert!(
                (gap - bar).abs() < 2. * TOLERANCE,
                "bar of {gap} at {pair:?}"
            );
        }
        let (first, last) = (beats.downbeats[0], *beats.downbeats.last().unwrap());
        assert!(first < bar + TOLERANCE, "first {first}");
        assert!(last > SECONDS as f64 - 2. * bar, "last {last}");
        assert_eq!(beats.loudness_db.len(), beats.downbeats.len());
    }

    #[test]
    fn four_minutes_keep_every_downbeat() {
        let beats = whole(&clip(song()), None).expect("a grid");
        assert!((beats.bpm - BPM).abs() < 1., "bpm {}", beats.bpm);
        check(&beats);
    }

    /// Two seconds of each chord in turn, as MIDI notes, over `mono`.
    fn chords(mono: &mut [f32], progression: [[u8; 4]; 4]) {
        // One chord a bar, changing on its first beat.
        let each = (4. * 60. / BPM * RATE as f32) as usize;
        for (at, sample) in mono.iter_mut().enumerate() {
            let t = at as f32 / RATE as f32;
            let hz = |note: u8| 440. * 2f32.powf((note as f32 - 69.) / 12.);
            let sum: f32 = progression[at / each % 4]
                .iter()
                .map(|&note| (std::f32::consts::TAU * hz(note) * t).sin())
                .sum();
            *sample = *sample * 0.8 + 0.04 * sum;
        }
    }

    /// A song that changes its key half way: each place has its own.
    #[test]
    fn the_key_is_that_of_the_place() {
        const C: [[u8; 4]; 4] = [
            [48, 60, 64, 67],
            [53, 65, 69, 72],
            [55, 67, 71, 74],
            [48, 60, 64, 67],
        ];
        let sharp = C.map(|chord| chord.map(|note| note + 6));
        let mut mono = song();
        let half = mono.len() / 2;
        chords(&mut mono[..half], C);
        chords(&mut mono[half..], sharp);

        let beats = whole(&clip(mono), None).expect("a grid");

        let major = |tonic| {
            Some(Key {
                tonic,
                mode: crate::key::Mode::Major,
            })
        };
        let at = [10., 60., 180., 235.].map(|second| beats.key_at(second));
        assert_eq!(at, [major(0), major(0), major(6), major(6)]);
    }

    /// Every beat alike: which is a bar's first cannot be told, the beat itself can.
    #[test]
    fn beats_are_handed_out_where_the_one_is_unsure() {
        let mut mono = clicks(BPM, SECONDS, 0.);
        let beat = (60. / BPM * RATE as f32) as usize;
        let one = mono[..beat].to_vec();
        for (at, sample) in mono.iter_mut().enumerate() {
            let phase = (at as f64 % (60. / BPM as f64 * RATE as f64)) as usize;
            *sample = one[phase.min(beat - 1)];
        }
        let clip = clip(mono);

        let found = heard(&clip, None);

        let Ok(Heard::Beats(beats)) = found else {
            panic!("{found:?}");
        };
        let step = 60. / BPM as f64;
        for &at in &beats.downbeats {
            let off = (at - (at / step).round() * step).abs();
            assert!(off < TOLERANCE, "{at:.3} is {off:.3} s off");
        }
        assert!(whole(&clip, None).is_err());
    }

    #[test]
    fn a_break_without_beats_keeps_the_count() {
        let mut mono = song();
        mono[110 * RATE as usize..130 * RATE as usize].fill(0.);

        let beats = whole(&clip(mono), None).expect("a grid");
        check(&beats);
        let quiet = beats.downbeats.iter().position(|&t| t > 115.).unwrap();
        assert!(beats.loudness_db[quiet] < beats.loudness_db[10] - 20.);
    }

    #[test]
    fn silence_around_the_music_is_no_bar() {
        let mut mono = vec![0.; 5 * RATE as usize];
        mono.extend(song());
        mono.extend(vec![0.; 5 * RATE as usize]);

        let beats = whole(&clip(mono), None).expect("a grid");
        assert!(
            beats.downbeats[0] > 5. - TOLERANCE,
            "{:?}",
            beats.downbeats[0]
        );
        let last = *beats.downbeats.last().unwrap();
        assert!(last < 5. + SECONDS as f64, "{last}");
    }

    #[test]
    fn a_free_tempo_is_not_trusted() {
        let mut mono = vec![0.; 120 * RATE as usize];
        let (mut at, mut seed) = (0, 7u32);
        while at + 1_000 < mono.len() {
            for (n, sample) in mono[at..at + 1_000].iter_mut().enumerate() {
                *sample = (1. - n as f32 / 1_000.) * if n % 100 < 50 { 0.8 } else { -0.8 };
            }
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            at += (RATE / 4) as usize + (seed >> 8) as usize % RATE as usize;
        }

        let found = whole(&clip(mono), None);
        assert!(found.is_err(), "{found:?}");
    }

    #[test]
    fn silence_has_no_bars() {
        let quiet = vec![0.; 30 * RATE as usize];
        assert_eq!(whole(&clip(quiet), None), Err(Untrusted::NoBeat));
    }
}
