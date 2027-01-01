//! Which tracked beat starts a bar, and how sure that is.
//!
//! ```text
//! per beat   kick, snare, chord change, bass note change, change of the sound
//! per stretch of four bars   a score for each of the four beats a bar may start on
//!            kick on 1 and 3, snare on 2 and 4   -> which two beats
//!            chords, bass, new parts on 1        -> which of them
//! all stretches   the best start, and its lead over the second best
//! bar by bar      whether another start leads for a while: the count slipped there
//! ```
//! Sure only when the lead is large, nearly every stretch sees it and no run of bars
//! speaks against it: a song in which nothing tells beat 1 from beat 3, or whose count slips
//! on the way, is unsure. A slip in the last two or three bars is too short to notice.

use super::Edge;
use super::envelope::Envelope;
use super::features::{Features, KINDS, Kind};

pub(crate) const BEATS_PER_BAR: usize = 4;
/// Beats of a stretch that votes: four bars, a common phrase.
const STRETCH: usize = 4 * BEATS_PER_BAR;
/// A value this many deviations from the song's usual says no more than this.
const CLIP: f32 = 3.;
/// What each feature weighs in a start's score.
const WEIGHTS: [(Kind, f32); KINDS] = [
    (Kind::Kick, 0.6),
    (Kind::Snare, 1.8),
    (Kind::Chord, 1.5),
    (Kind::Bass, 1.0),
    (Kind::Sound, 1.0),
    (Kind::Loud, 0.4),
];
/// The least a feature must usually vary, so that noise in one that never does stays small.
const LEAST_DEVIATION: [f32; KINDS] = [0.5, 0.5, 0.05, 0.05, 0.3, 0.3];
/// The lead over the second best start that counts as sure.
const SURE_LEAD: f32 = 0.5;
/// The lead must be this many times its own standard error.
const SURE_ERRORS: f32 = 2.5;
/// The share of the stretches that must put the best start before every other.
const SURE_SHARE: f32 = 0.8;
/// How far another start may lead over some bars in a row, their scores added up: a few bars
/// of a clear count reach it, a fill or a quiet start does not.
const SLIP: f32 = 8.;
/// Stretches needed to say anything at all.
const MIN_STRETCHES: usize = 3;
/// `BarStart::confidence` of a lead that is just enough.
pub(crate) const SURE: f32 = 0.5;

pub(crate) struct BarStart {
    /// Index (0..4) of the first tracked beat that starts a bar.
    pub first: usize,
    /// 0..=1, how clearly it leads every other beat of the bar; `SURE` and above is sure.
    pub confidence: f32,
}

type Scores = [f32; BEATS_PER_BAR];

/// Each value in deviations from the usual one of the `sounding` beats; silent ones say
/// nothing.
fn standard(values: &[f32], sounding: &[bool], least: f32) -> Vec<f32> {
    let heard = || {
        values
            .iter()
            .zip(sounding)
            .filter(|(_, s)| **s)
            .map(|(v, _)| *v)
    };
    let n = heard().count().max(1) as f32;
    let mean = heard().sum::<f32>() / n;
    let deviation = (heard().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    let deviation = deviation.max(least);

    let of = |(v, sounding): (&f32, &bool)| {
        if !sounding {
            return 0.;
        }
        ((v - mean) / deviation).clamp(-CLIP, CLIP)
    };
    values.iter().zip(sounding).map(of).collect()
}

/// The mean of `values` on each beat of the bar, within `range`.
fn by_beat(values: &[f32], range: std::ops::Range<usize>) -> Scores {
    let mut sum = [0.; BEATS_PER_BAR];
    let mut count = [0u32; BEATS_PER_BAR];
    for k in range {
        sum[k % BEATS_PER_BAR] += values[k];
        count[k % BEATS_PER_BAR] += 1;
    }
    std::array::from_fn(|i| sum[i] / count[i].max(1) as f32)
}

/// How well each start explains one feature's `mean` on each beat.
fn fit(kind: Kind, mean: Scores) -> Scores {
    let usual = mean.iter().sum::<f32>() / BEATS_PER_BAR as f32;
    let at = |i: usize| mean[i % BEATS_PER_BAR];
    // Beats 1 and 3 of a bar starting at `p`, against its beats 2 and 4.
    let pairs = |p: usize| (at(p) + at(p + 2) - at(p + 1) - at(p + 3)) / 2.;

    std::array::from_fn(|p| match kind {
        Kind::Kick => pairs(p),
        // Both backbeats above both others: one loud beat is an accent, no snare.
        Kind::Snare => (at(p + 1).min(at(p + 3)) - at(p).max(at(p + 2))).max(0.),
        Kind::Chord | Kind::Bass | Kind::Sound | Kind::Loud => at(p) - usual,
    })
}

/// The score of each start over the beats of `range`.
fn scores(features: &[Vec<f32>; KINDS], range: std::ops::Range<usize>) -> Scores {
    let mut total = [0.; BEATS_PER_BAR];
    for (kind, weight) in WEIGHTS {
        let mean = by_beat(&features[kind as usize], range.clone());
        for (total, fit) in total.iter_mut().zip(fit(kind, mean)) {
            *total += weight * fit;
        }
    }
    total
}

/// The best and the second best start.
fn leading(total: Scores) -> (usize, usize) {
    let mut order: [usize; BEATS_PER_BAR] = std::array::from_fn(|i| i);
    order.sort_by(|&a, &b| total[b].total_cmp(&total[a]));
    (order[0], order[1])
}

fn mean(stretches: &[Scores]) -> Scores {
    let n = stretches.len().max(1) as f32;
    std::array::from_fn(|p| stretches.iter().map(|s| s[p]).sum::<f32>() / n)
}

/// How clearly the start that leads over all stretches leads in each of them. `near` is
/// the half a mix plays: where it counts otherwise (a bar of three on the way), it has the
/// say, unsure.
fn verdict(stretches: &[Scores], near: &[Scores]) -> BarStart {
    let n = stretches.len().max(1) as f32;
    let total = mean(stretches);
    let (best, second) = leading(total);
    let (there, _) = leading(mean(near));
    if stretches.len() < MIN_STRETCHES || there != best {
        return BarStart {
            first: there,
            confidence: 0.,
        };
    }

    let lead = total[best] - total[second];
    let spread = stretches
        .iter()
        .map(|s| (s[best] - s[second] - lead).powi(2))
        .sum::<f32>()
        / (n - 1.);
    let errors = lead / (spread / n).sqrt().max(f32::EPSILON);
    let agree = stretches.iter().filter(|s| leading(**s).0 == best);
    let share = agree.count() as f32 / n;
    let enough = (lead / SURE_LEAD)
        .min(errors / SURE_ERRORS)
        .min(share / SURE_SHARE);
    BarStart {
        first: best,
        confidence: (enough * SURE).clamp(0., 1.),
    }
}

/// The furthest any other start gets ahead of `best` over bars in a row, wherever they lie.
/// ```text
/// best leads by 2 a bar, three bars on the way are off by two beats:
///     0 0 +3 +6 +9 +7 +5 ...   -> 9
/// ```
fn ahead(bars: &[Scores], best: usize) -> f32 {
    let mut sum = [0.; BEATS_PER_BAR];
    let mut most = 0_f32;
    for bar in bars {
        for (sum, score) in sum.iter_mut().zip(bar) {
            // Never below 0: what `best` gained before does not hide the slip.
            *sum = (*sum + score - bar[best]).max(0.);
            most = most.max(*sum);
        }
    }
    most
}

/// The first beat of the bars.
pub(crate) fn bar_start(env: &Envelope, frames: &[f64], period: f64, edge: Edge) -> BarStart {
    let raw = Features::of(env, frames, period);
    let features =
        std::array::from_fn(|i| standard(&raw.values[i], &raw.sounding, LEAST_DEVIATION[i]));

    // Stretches counted from the edge, so that what is left over lies far from it.
    let count = frames.len() / STRETCH;
    let skip = match edge {
        Edge::Start => 0,
        Edge::End => frames.len() - count * STRETCH,
    };
    let stretches: Vec<Scores> = (0..count)
        .map(|at| scores(&features, skip + at * STRETCH..skip + (at + 1) * STRETCH))
        .collect();
    let half = count.div_ceil(2);
    let near = match edge {
        Edge::Start => &stretches[..half],
        Edge::End => &stretches[count - half..],
    };
    let found = verdict(&stretches, near);

    // A slip near an end, or made good later, leaves most stretches agreed, yet its bars are off.
    let bars: Vec<Scores> = (0..frames.len() / BEATS_PER_BAR)
        .map(|at| scores(&features, at * BEATS_PER_BAR..(at + 1) * BEATS_PER_BAR))
        .collect();
    if ahead(&bars, found.first) > SLIP {
        return BarStart {
            confidence: 0.,
            ..found
        };
    }
    found
}
