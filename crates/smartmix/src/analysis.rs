//! The beat grid at one end of a track, from a mono excerpt the player decoded.
//!
//! ```text
//! excerpt 60 s -> trim silence -> 55 s next to the music -> beat::analyze
//!        -> last/first 32 downbeats, each bar's loudness, the key
//!        -> trust judgement (tempo tag, confidence) -> grid
//! ```

use std::fmt;
use std::ops::Range;

use klang_dsp::End;

use crate::beat;
use crate::key;
use crate::record::EndBeats;

mod whole;

pub use whole::{Heard, SongBeats, heard, whole};

/// A mono excerpt of one end of a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub mono: Vec<f32>,
    pub rate: u32,
    /// Seconds into the track where `mono` begins, so downbeats come out as
    /// seconds into the track (0 for a head, track length minus the excerpt for a tail).
    pub start: f64,
}

/// Why an analysis cannot be trusted to mix on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Untrusted {
    /// Silence, or nothing the analysis could find a beat in.
    NoBeat,
    /// A grid was found, but its tempo or bars are not sure enough.
    Unsure {
        bpm: f32,
        confidence: f32,
        why: Doubt,
    },
}

/// What tipped a grid over to untrusted. The beats are asked first, so `Meter` and
/// `One` say they are sure and only the bars are not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// The bars are not four beats.
    Meter,
    /// Which beat of the bar is the first.
    One,
    /// The tempo tag says another tempo.
    Tag,
    /// No one tempo stands out.
    Tempo,
}

impl fmt::Display for Doubt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Doubt::Meter => "not four beats a bar",
            Doubt::One => "unsure which beat is beat one",
            Doubt::Tag => "the tempo tag says otherwise",
            Doubt::Tempo => "unsure tempo",
        })
    }
}

impl fmt::Display for Untrusted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Untrusted::NoBeat => write!(f, "no steady beat"),
            Untrusted::Unsure {
                bpm,
                confidence,
                why,
            } => {
                write!(
                    f,
                    "not sure of the beat ({bpm:.1} BPM, confidence {confidence:.2}): {why}"
                )
            }
        }
    }
}

impl std::error::Error for Untrusted {}

/// How much of each end the analysis needs.
pub const EXCERPT_SECONDS: f32 = 60.;
/// How much of the excerpt next to the music's edge is analysed.
const ANALYSIS_SECONDS: f64 = 55.;
/// Downbeats kept next to the edge: a 16-bar mix, its ramp, and room to
/// find a phrase.
const KEEP_DOWNBEATS: usize = 32;
/// Downbeats an end must have free of doubt next to its edge: a ramp of two bars and the
/// shortest mix.
const LEAST_RUN: usize = 8;
const SILENCE_WINDOW_SECONDS: f64 = 0.05;
const SILENCE_DB: f32 = -50.;
/// Confidence a tempo the track's tag confirms must reach.
pub const CONFIRMED_MIN: f32 = 0.2;
/// How far the analysed tempo may be from the tag, as a share.
const TAG_TOLERANCE: f32 = 0.02;
/// Tempos the tag may state at half or double time.
const TAG_MULTIPLES: [f32; 3] = [0.5, 1., 2.];
/// Below this the bar's first beat may be its second, which puts kick on snare.
pub const DOWNBEAT_MIN: f32 = beat::DOWNBEAT_SURE;
/// Loudness of a bar with no signal, so the log stays finite.
const QUIET_DB: f32 = -120.;

/// The span of samples between the first and last 50 ms window above -50 dBFS.
fn music_span(samples: &[f32], rate: u32) -> Option<Range<usize>> {
    let window = ((rate as f64 * SILENCE_WINDOW_SECONDS) as usize).max(1);
    let floor = 10f32.powf(SILENCE_DB / 20.);
    let loud = |chunk: &[f32]| {
        let mean_square = chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32;
        mean_square.sqrt() >= floor
    };

    let first = samples.chunks(window).position(loud)?;
    let last = samples.chunks(window).rposition(loud)?;
    Some(first * window..((last + 1) * window).min(samples.len()))
}

/// RMS in dBFS of each bar of `clip` between consecutive `downbeats`
/// (seconds into the track).
fn bar_loudness(clip: &Clip, downbeats: &[f64]) -> Vec<f32> {
    let index = |time: f64| {
        let at = ((time - clip.start) * clip.rate as f64).max(0.) as usize;
        at.min(clip.mono.len())
    };
    downbeats
        .windows(2)
        .map(|bar| {
            let samples = &clip.mono[index(bar[0])..index(bar[1])];
            if samples.is_empty() {
                return QUIET_DB;
            }
            let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
            (10. * mean_square.log10()).max(QUIET_DB)
        })
        .collect()
}

/// The downbeats of `found` from the music's edge up to the first doubted one, which a mix
/// can play, and how sure they are: not at all where too few are left.
fn undoubted<'a>(times: &'a [f64], found: &beat::Beats, end: End) -> (&'a [f64], f32) {
    let run = match end {
        End::Head => 0..found.doubted.first().copied().unwrap_or(times.len()),
        End::Tail => found.doubted.last().map_or(0, |&last| last + 1)..times.len(),
    };
    // Nothing doubted: however few there are is for the mix to judge.
    if run.len() < times.len().min(LEAST_RUN) {
        return (times, 0.);
    }
    (&times[run], found.downbeat_confidence)
}

/// The downbeats nearest the music's edge in `clip`, in seconds into the track.
fn analyze_clip(clip: &Clip, end: End) -> Option<EndBeats> {
    let span = music_span(&clip.mono, clip.rate)?;
    let longest = (ANALYSIS_SECONDS * clip.rate as f64) as usize;
    let segment = match end {
        End::Tail => span.end.saturating_sub(longest).max(span.start)..span.end,
        End::Head => span.start..span.end.min(span.start + longest),
    };

    let edge = match end {
        End::Tail => beat::Edge::End,
        End::Head => beat::Edge::Start,
    };
    let found = beat::analyze(&clip.mono[segment.clone()], clip.rate, edge)?;
    let origin = clip.start + segment.start as f64 / clip.rate as f64;
    let times: Vec<f64> = found.downbeats.iter().map(|t| origin + t).collect();
    let (times, downbeat_confidence) = undoubted(&times, &found, end);
    let kept = match end {
        End::Tail => &times[times.len().saturating_sub(KEEP_DOWNBEATS)..],
        End::Head => &times[..times.len().min(KEEP_DOWNBEATS)],
    };

    Some(EndBeats {
        bpm: found.bpm,
        confidence: found.confidence,
        residual_ms: found.residual_ms,
        downbeat_confidence,
        key: key::detect(&clip.mono[segment], clip.rate),
        loudness_db: bar_loudness(clip, kept),
        downbeats: kept.to_vec(),
    })
}

/// The grid at `end` of the track `clip` comes from. `tempo_tag` is the
/// track's tempo from its file tag or another source, if known. Errs when
/// there is no grid or it cannot be trusted.
pub fn analyse(clip: &Clip, end: End, tempo_tag: Option<f32>) -> Result<EndBeats, Untrusted> {
    let beats = analyze_clip(clip, end).ok_or(Untrusted::NoBeat)?;
    match doubt(&beats, tempo_tag) {
        None => Ok(beats),
        Some(why) => Err(unsure(&beats, why)),
    }
}

fn unsure(beats: &EndBeats, why: Doubt) -> Untrusted {
    Untrusted::Unsure {
        bpm: beats.bpm,
        confidence: beats.confidence,
        why,
    }
}

/// Why `beats` cannot be trusted, if so: its bars must be sure, a tempo the tag
/// confirms needs little confidence, a contradicted one none is enough, and
/// a track with no tag has to sound steady on its own.
fn doubt(beats: &EndBeats, tag: Option<f32>) -> Option<Doubt> {
    if let Some(why) = tempo_doubt(beats, tag) {
        return Some(why);
    }
    if beats.downbeat_confidence >= DOWNBEAT_MIN {
        return None;
    }

    // Only music in four gets downbeats.
    Some(if beats.downbeats.is_empty() {
        Doubt::Meter
    } else {
        Doubt::One
    })
}

/// Why the tempo of `beats`, and with it each beat, cannot be trusted, if so. Asked
/// before the bars: a refusal that names the bars says the beats are sure.
fn tempo_doubt(beats: &EndBeats, tag: Option<f32>) -> Option<Doubt> {
    let Some(tag) = tag.filter(|tag| *tag > 0.) else {
        // Bars not in four lower the confidence too; then they are what is said.
        let off_meter = beats.downbeats.is_empty() && beats.downbeat_confidence < DOWNBEAT_MIN;
        let needed = beat::CONFIDENT * if off_meter { beat::OFF_METER } else { 1. };
        return (beats.confidence < needed).then_some(Doubt::Tempo);
    };

    let confirmed = TAG_MULTIPLES.iter().any(|multiple| {
        let expected = tag * multiple;
        (beats.bpm - expected).abs() <= expected * TAG_TOLERANCE
    });
    if !confirmed {
        return Some(Doubt::Tag);
    }
    (beats.confidence < CONFIRMED_MIN).then_some(Doubt::Tempo)
}

#[cfg(test)]
fn trusted(beats: &EndBeats, tag: Option<f32>) -> bool {
    doubt(beats, tag).is_none()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const RATE: u32 = 11_025;

    /// A kick on every beat, louder on each bar's first, and a hat between.
    pub(crate) fn clicks(bpm: f32, seconds: f32, tail_silence: f32) -> Vec<f32> {
        let total = ((seconds + tail_silence) * RATE as f32) as usize;
        let mut out = vec![0.; total];
        let beat = 60. / bpm;
        let mut index = 0;
        loop {
            let at = (index as f32 * beat * RATE as f32) as usize;
            if at >= (seconds * RATE as f32) as usize {
                break;
            }

            let gain = if index % 4 == 0 { 1. } else { 0.6 };
            for n in 0..(0.12 * RATE as f32) as usize {
                let t = n as f32 / RATE as f32;
                let tone = (2. * std::f32::consts::PI * (50. + 60. * (-t * 30.).exp()) * t).sin();
                if let Some(sample) = out.get_mut(at + n) {
                    *sample += gain * tone * (-t * 25.).exp();
                }
            }

            let hat = at + (beat * RATE as f32 / 2.) as usize;
            for n in 0..(0.03 * RATE as f32) as usize {
                let noise = ((n * 7919 + 13) % 201) as f32 / 100. - 1.;
                if let Some(sample) = out.get_mut(hat + n) {
                    *sample += 0.2 * noise * (1. - n as f32 / (0.03 * RATE as f32));
                }
            }
            index += 1;
        }
        out
    }

    /// A snare on beats 2 and 4, so the bar's first beat is known where
    /// kicks alone cannot say.
    pub(crate) fn add_snares(mono: &mut [f32], bpm: f32) {
        const SNARE_SECONDS: f32 = 0.15;
        const SNARE_GAIN: f32 = 0.5;
        const BODY_HZ: f32 = 180.;
        const BODY_GAIN: f32 = 0.3;
        let beat = 60. / bpm;
        let mut noise = 12_345u32;
        for index in (1..).step_by(2) {
            let at = (index as f32 * beat * RATE as f32) as usize;
            if at >= mono.len() {
                return;
            }

            for n in 0..(SNARE_SECONDS * RATE as f32) as usize {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = (noise >> 8) as f32 / (1u32 << 23) as f32 - 1.;
                let t = n as f32 / RATE as f32;
                let body = (std::f32::consts::TAU * BODY_HZ * t).sin() * (-t / 0.03).exp();
                if let Some(sample) = mono.get_mut(at + n) {
                    *sample += SNARE_GAIN * (BODY_GAIN * body + white * (-t / 0.05).exp());
                }
            }
        }
    }

    fn beats(bpm: f32, confidence: f32) -> EndBeats {
        EndBeats {
            bpm,
            confidence,
            ..EndBeats::fixture()
        }
    }

    #[test]
    fn silence_at_both_ends_is_trimmed() {
        let mut samples = vec![0.; RATE as usize];
        samples.extend(vec![0.5; 2 * RATE as usize]);
        samples.extend(vec![0.; RATE as usize]);

        let span = music_span(&samples, RATE).expect("music");
        let window = (RATE as f64 * SILENCE_WINDOW_SECONDS) as usize;
        assert!(span.start.abs_diff(RATE as usize) <= window);
        assert!(span.end.abs_diff(3 * RATE as usize) <= window);
        assert_eq!(music_span(&vec![0.001; 5 * RATE as usize], RATE), None);
    }

    #[test]
    fn a_click_clip_is_analysed() {
        let clip = Clip {
            rate: RATE,
            mono: clicks(128., 60., 4.),
            start: 100.,
        };

        let first = analyze_clip(&clip, End::Tail).expect("a grid");
        assert!((first.bpm - 128.).abs() < 2., "bpm {}", first.bpm);
        assert!(first.downbeats.len() <= KEEP_DOWNBEATS && first.downbeats.len() > 8);
        assert!(first.downbeats.windows(2).all(|p| p[0] < p[1]));
        assert_eq!(first.loudness_db.len(), first.downbeats.len() - 1);
        assert!(first.loudness_db.iter().all(|db| (-40. ..0.).contains(db)));

        // The music ends 60 s into the clip, 160 s into the track.
        let last = *first.downbeats.last().expect("downbeats");
        assert!(last <= 160. + 1e-6 && last > 150., "last {last}");
    }

    /// A mix plays no doubted bar: each end keeps the run next to its edge.
    #[test]
    fn an_end_keeps_the_bars_up_to_the_first_doubted_one() {
        let times: Vec<f64> = (0..20).map(f64::from).collect();
        let found = |doubted: &[usize]| beat::Beats {
            bpm: 120.,
            confidence: 1.,
            residual_ms: 0.,
            beats: vec![],
            downbeats: times.clone(),
            downbeat_confidence: 0.9,
            doubted: doubted.to_vec(),
        };
        let kept = |doubted: &[usize], end| {
            let found = found(doubted);
            let (run, confidence) = undoubted(&times, &found, end);
            (run.to_vec(), confidence)
        };

        assert_eq!(kept(&[9, 10], End::Head), (times[..9].to_vec(), 0.9));
        assert_eq!(kept(&[9, 10], End::Tail), (times[11..].to_vec(), 0.9));
        // Too few are left next to the edge.
        assert_eq!(kept(&[5], End::Head).1, 0.);
        assert_eq!(kept(&[14], End::Tail).1, 0.);
    }

    #[test]
    fn a_head_keeps_the_first_downbeats_after_the_music_starts() {
        let mut mono = vec![0.; 2 * RATE as usize];
        mono.extend(clicks(128., 58., 0.));
        let clip = Clip {
            rate: RATE,
            mono,
            start: 0.,
        };

        let grid = analyze_clip(&clip, End::Head).expect("a grid");
        assert!(grid.downbeats[0] >= 1.9, "first {}", grid.downbeats[0]);
        assert!(grid.downbeats[0] < 2. + 60. * 4. / 128.);
    }

    #[test]
    fn silence_has_no_beat() {
        let clip = Clip {
            rate: RATE,
            mono: vec![0.; 30 * RATE as usize],
            start: 0.,
        };
        assert_eq!(analyse(&clip, End::Head, None), Err(Untrusted::NoBeat));
    }

    #[test]
    fn a_contradicting_tag_is_unsure() {
        let clip = Clip {
            rate: RATE,
            mono: {
                let mut mono = clicks(128., 60., 4.);
                add_snares(&mut mono, 128.);
                mono
            },
            start: 0.,
        };
        let error = analyse(&clip, End::Tail, Some(90.)).expect_err("tag contradicts");
        assert!(matches!(error, Untrusted::Unsure { .. }), "{error}");
    }

    #[test]
    fn a_tag_confirms_a_tempo_at_half_or_double_time() {
        assert!(trusted(&beats(128.5, 0.25), Some(128.)));
        assert!(trusted(&beats(64., 0.25), Some(128.)));
        assert!(trusted(&beats(256., 0.25), Some(128.)));
        assert!(!trusted(&beats(128., 0.1), Some(128.)), "too unsure");
    }

    #[test]
    fn a_contradicting_tag_rejects() {
        assert!(!trusted(&beats(140., 0.9), Some(128.)));
        assert!(!trusted(&beats(131., 0.9), Some(128.)));
    }

    #[test]
    fn unsure_bars_are_not_trusted() {
        let unsure = EndBeats {
            downbeat_confidence: DOWNBEAT_MIN - 0.01,
            ..beats(128., 0.9)
        };
        assert!(!trusted(&unsure, None));
        assert!(!trusted(&unsure, Some(128.)));
    }

    /// "Unsure which beat is beat one" promises sure beats.
    #[test]
    fn the_beats_are_asked_before_the_bars() {
        let unsure = EndBeats {
            downbeat_confidence: 0.,
            ..beats(128., 0.9)
        };
        assert_eq!(doubt(&unsure, Some(90.)), Some(Doubt::Tag));
        assert_eq!(doubt(&unsure, Some(128.)), Some(Doubt::Meter));
    }

    #[test]
    fn no_tag_needs_a_steady_tempo() {
        assert!(trusted(&beats(128., beat::CONFIDENT), None));
        assert!(!trusted(&beats(128., beat::CONFIDENT - 0.01), None));
        assert!(trusted(&beats(128., 0.9), Some(0.)));
    }
}
