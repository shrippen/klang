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

use super::{Clip, Untrusted, bar_loudness, music_span, trusted};
use crate::beat;
use crate::grid;
use crate::record::EndBeats;

/// What is left after the last downbeat is a bar from this share of one on.
const LAST_BAR_MIN: f64 = 0.5;

/// The bar grid of a whole song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongBeats {
    pub bpm: f32,
    pub confidence: f32,
    /// Seconds into the track where each bar begins, ascending.
    pub downbeats: Vec<f64>,
    /// RMS in dBFS of each bar, one per downbeat.
    pub loudness_db: Vec<f32>,
}

/// The bars of the whole track `clip` holds, trusted as a mix's grid is (`tempo_tag` as
/// for `analyse`). The tracker runs over all of it, so a break keeps the count.
pub fn whole(clip: &Clip, tempo_tag: Option<f32>) -> Result<SongBeats, Untrusted> {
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
        key_margin: 0.,
        downbeats: found.downbeats.iter().map(|t| origin + t).collect(),
        loudness_db: vec![],
    };
    if !trusted(&beats, tempo_tag) || beats.downbeats.len() < 2 {
        return Err(Untrusted::Unsure {
            bpm: beats.bpm,
            confidence: beats.confidence,
        });
    }

    let mut edges = grid::steady(&beats);
    let end = seconds(span.end);
    let bar = (edges[edges.len() - 1] - edges[0]) / (edges.len() - 1) as f64;
    if end - edges[edges.len() - 1] < bar * LAST_BAR_MIN {
        edges.pop();
    }
    edges.push(end);
    let loudness_db = bar_loudness(clip, &edges);
    edges.pop();

    Ok(SongBeats {
        bpm: beats.bpm,
        confidence: beats.confidence,
        downbeats: edges,
        loudness_db,
    })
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
