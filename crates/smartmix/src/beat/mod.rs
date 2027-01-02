//! Tempo, beats and downbeats of a mono PCM excerpt. Pure signal processing:
//! no I/O, no allocation beyond the analysis itself.
//!
//! ```text
//! pcm -> decimate -> flux of many bands (onset), of bass and whole (sharp onsets)
//!     -> autocorrelation of onset (tempo) -> path over onset, placed on sharp (beats)
//!     -> kick, snare, chord, bass and sound changes voting per stretch
//!        (downbeats, only for 4/4)
//! ```

mod bars;
mod chroma;
mod envelope;
mod features;
mod meter;
mod peaks;
mod quality;
mod spectral;
mod tempo;
mod track;

#[cfg(test)]
mod bench;

#[cfg(test)]
mod tests;

/// Excerpts shorter than this (seconds) give no reliable tempo.
const MIN_SECONDS: f32 = 8.0;
/// Beats per bar; downbeats are picked among this many phases.
/// Fewer tracked beats than this give no tempo.
const MIN_BEATS: usize = 4;
use bars::BEATS_PER_BAR;
pub(crate) use bars::SURE as DOWNBEAT_SURE;
pub(crate) use chroma::{CHROMA_BLOCK, PITCH_CLASSES, chroma, chroma_blocks, chroma_sum};
/// Confidence factor for music that is not in 4/4.
pub(crate) const OFF_METER: f32 = 0.3;
/// `Beats::confidence` at or above this is a steady tempo.
pub(crate) const CONFIDENT: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Beats {
    /// Median tempo of the tracked beats.
    pub bpm: f32,
    /// 0..=1, how clearly the excerpt has one steady tempo.
    pub confidence: f32,
    /// RMS deviation of the beats from a smoothly changing tempo, in ms.
    pub residual_ms: f32,
    /// Tracked beat times in seconds from the excerpt's first sample,
    /// ascending; the spacing follows the music and may vary.
    pub beats: Vec<f64>,
    /// The subset of `beats` that start a 4-beat bar.
    pub downbeats: Vec<f64>,
    /// 0..=1, how sure the bar's first beat is told from its second; 0
    /// without bars.
    pub downbeat_confidence: f32,
    /// Indices into `downbeats`, ascending: the count slipped around there, or seems to.
    pub doubted: Vec<usize>,
}

/// The side of an excerpt a mix plays: the start of a track's head, the end
/// of its tail. Where the bar count is in doubt, that side decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    Start,
    End,
}

/// Which of `count` downbeats lie in a doubted bar. The bars are counted from the first
/// tracked beat, so a downbeat off it lies in two; the beats left over go with the last.
fn doubted_downbeats(start: &bars::BarStart, count: usize) -> Vec<usize> {
    let bars = &start.doubted;
    let doubted = |at: usize| bars.get(at).or(bars.last()).is_some_and(|&doubted| doubted);
    let spans_next = start.first > 0;
    (0..count)
        .filter(|&i| doubted(i) || spans_next && doubted(i + 1))
        .collect()
}

/// `None` when the excerpt is too short (< ~8 s) or has no onsets (silence).
pub(crate) fn analyze(mono: &[f32], rate: u32, edge: Edge) -> Option<Beats> {
    if rate == 0 || (mono.len() as f32) < MIN_SECONDS * rate as f32 {
        return None;
    }

    let env = envelope::compute(mono, rate)?;
    let tempo = tempo::estimate(&env.onset, env.rate)?;
    let frames = track::track(&env.onset, &env.sharp, tempo.period as f64);
    if frames.len() < MIN_BEATS {
        return None;
    }

    let frame_s = env.hop as f64 / env.sample_rate as f64;
    let beats: Vec<f64> = frames.iter().map(|f| f * frame_s).collect();
    let residual_ms = quality::residual_ms(&beats);
    let mut confidence = tempo.confidence
        * quality::onset_share(&env.sharp, &frames)
        * quality::steadiness(residual_ms)
        * quality::continuity(&beats);

    let mut downbeats = Vec::new();
    let mut downbeat_confidence = 0.0;
    let mut doubted = Vec::new();
    if meter::is_four(&env.sharp, &frames) {
        let start = bars::bar_start(&env, &frames, tempo.period as f64, edge);
        downbeat_confidence = start.confidence;
        // The tracker carries beats to the very end: a bar needs half of itself there.
        let half_bar = (BEATS_PER_BAR / 2) as f64 * f64::from(tempo.period) * frame_s;
        let last = mono.len() as f64 / f64::from(rate) - half_bar;
        downbeats = beats
            .iter()
            .skip(start.first)
            .step_by(BEATS_PER_BAR)
            .copied()
            .filter(|&at| at < last)
            .collect();
        doubted = doubted_downbeats(&start, downbeats.len());
    } else {
        confidence *= OFF_METER;
    }

    Some(Beats {
        bpm: quality::bpm(&beats),
        confidence,
        residual_ms,
        beats,
        downbeats,
        downbeat_confidence,
        doubted,
    })
}
