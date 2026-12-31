//! A short mix that starts on a bar of the song playing, wherever it is: the same planner,
//! over a few bars from there, without the bars that ease the tempo before.
//!
//! ```text
//! A's bars   |    |    |    |    |    |
//!               ^ from  |---- mix ----|
//! B's bars            |    |    |          B enters on its first bar
//! ```

use klang_dsp::Plan;

use crate::Refusal;
use crate::analysis::SongBeats;
use crate::grid;
use crate::plan;
use crate::record::EndBeats;
use crate::style::{Bars, Phrases, Style};

/// Bars the mix lasts: the person asked to move on.
const MIX_BARS: usize = 2;
/// The bar line it starts on lies at most this many bar lengths ahead; further, a break
/// without bars lies between.
const WAIT_BARS: f64 = 1.25;
/// Bars on either side that steady the ones mixed over.
const AROUND: usize = 4;

/// The bars `from..=from + MIX_BARS` of `song`, steadied by those around them.
fn steadied(song: &SongBeats, from: usize) -> Option<EndBeats> {
    let low = from.saturating_sub(AROUND);
    let high = (from + MIX_BARS + 1 + AROUND).min(song.downbeats.len());
    let around = EndBeats {
        bpm: song.bpm,
        confidence: song.confidence,
        residual_ms: 0.,
        downbeat_confidence: 1.,
        key: None,
        downbeats: song.downbeats.get(low..high)?.to_vec(),
        loudness_db: song.loudness_db.get(low..high.checked_sub(1)?)?.to_vec(),
    };
    let bars = from - low..=from - low + MIX_BARS;

    Some(EndBeats {
        downbeats: grid::steady(&around).get(bars.clone())?.to_vec(),
        loudness_db: around.loudness_db.get(*bars.start()..*bars.end())?.to_vec(),
        ..around
    })
}

/// The plan for mixing out of `song` into `head_b`, starting on the first bar of `song` at or
/// after `from_s`. A song's grid carries no key, so keys are not compared.
pub fn plan_from(
    song: &SongBeats,
    from_s: f64,
    head_b: &EndBeats,
    style: &Style,
) -> Result<Plan, Refusal> {
    let first = song.downbeats.partition_point(|&at| at < from_s);
    let tail = steadied(song, first).ok_or(Refusal::NoFit)?;
    let bar = tail.downbeats[1] - tail.downbeats[0];
    if tail.downbeats[0] - from_s > bar * WAIT_BARS {
        return Err(Refusal::NoFit);
    }

    let short = Style {
        bars: Bars::Fixed(MIX_BARS),
        phrases: Phrases::Ignore,
        ..*style
    };
    let planned = plan::plan(&tail, head_b, &short, 0);
    planned.map(|planned| planned.plan).ok_or(Refusal::NoFit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR_S: f64 = 2.;

    fn song(bars: usize) -> SongBeats {
        SongBeats {
            bpm: 120.,
            confidence: 1.,
            downbeats: (0..bars).map(|k| k as f64 * BAR_S).collect(),
            loudness_db: vec![-12.; bars],
        }
    }

    fn head() -> EndBeats {
        EndBeats {
            downbeats: (0..9).map(|k| 0.5 + k as f64 * BAR_S).collect(),
            loudness_db: vec![-12.; 8],
            ..EndBeats::fixture()
        }
    }

    #[test]
    fn the_mix_starts_on_the_next_bar_and_b_on_its_first() {
        let plan = plan_from(&song(40), 10.3, &head(), &Style::default()).expect("a plan");

        assert!((plan.start - 12.).abs() < 1e-9, "{}", plan.start);
        assert!((plan.entry - 0.5).abs() < 1e-9, "{}", plan.entry);
        assert!((plan.length - 2. * BAR_S).abs() < 1e-9);
        assert!((plan.outgoing.speed[1] - 1.).abs() < 1e-4);
    }

    #[test]
    fn jittery_bars_are_steadied() {
        let mut jittery = song(40);
        for (i, at) in jittery.downbeats.iter_mut().enumerate() {
            *at += 0.03 * (i as f64 * 1.7).sin();
        }

        let plan = plan_from(&jittery, 10.3, &head(), &Style::default()).expect("a plan");

        assert!((plan.start - 12.).abs() < 0.02, "{}", plan.start);
    }

    #[test]
    fn a_break_or_too_few_bars_left_are_refused() {
        let mut broken = song(40);
        broken.downbeats.drain(6..12);
        broken.loudness_db.truncate(34);
        let refused = Err(Refusal::NoFit);

        assert_eq!(
            plan_from(&broken, 10.3, &head(), &Style::default()),
            refused
        );
        assert_eq!(
            plan_from(&song(8), 10.3, &head(), &Style::default()),
            refused
        );
        assert_eq!(plan_from(&song(0), 0., &head(), &Style::default()), refused);
    }
}
