//! Smart mix planner: how to mix out of one track into the next on the beat.
//!
//! Pure: the player decodes excerpts, keeps the analyses and plays the plan.
//!
//! ```text
//! player: excerpt of A's tail -> analyse -> EndBeats  (cached by the player)
//!         excerpt of B's head -> analyse -> EndBeats
//!         plan(tail_a, head_b, style) -> klang_dsp::Plan, or why not
//! player: the whole track -> whole -> SongBeats, its bars for a picture
//! ```

mod analysis;
mod beat;
mod grid;
mod key;
mod onbeat;
mod phrase;
mod plan;
mod record;
mod style;

use std::fmt;

use klang_dsp::Plan;
use log::info;

pub use analysis::{Clip, EXCERPT_SECONDS, SongBeats, Untrusted, analyse, whole};
pub use key::{Key, Mode};
pub use onbeat::plan_from;
pub use record::EndBeats;
pub use style::Style;

use plan::Planned;
use style::KeyRule;

/// Semitones per octave, for the pitch a turntable's speed change moves.
const SEMITONES: f64 = 12.;

/// Why a pair of tracks is not mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The tempos or bar grids do not line up within the tempo limits.
    NoFit,
    /// The style asks for matching keys and these clash.
    KeysClash,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoFit => write!(f, "the tracks do not line up within the tempo limits"),
            Refusal::KeysClash => write!(f, "the keys clash"),
        }
    }
}

impl std::error::Error for Refusal {}

/// Whether the keys clash, with A moved by the pitch its speed change
/// brings; unknown keys never clash.
fn keys_clash(tail: &EndBeats, head: &EndBeats, speed: f64) -> bool {
    let (Some(a), Some(b)) = (tail.key, head.key) else {
        return false;
    };
    let shift = (SEMITONES * speed.log2()).round() as i32;
    !a.shifted(shift).mixes_with(b)
}

/// The plan for mixing out of `tail_a` into `head_b`. `plan.start` is
/// seconds into A, `plan.entry` seconds into B.
pub fn plan(tail_a: &EndBeats, head_b: &EndBeats, style: &Style) -> Result<Plan, Refusal> {
    let Some(Planned {
        plan,
        bars,
        speed,
        cut_bars,
    }) = plan::plan(tail_a, head_b, style, plan::RAMP_BARS)
    else {
        info!(
            "smartmix: {:.1} BPM and {:.1} BPM do not line up within the tempo limits",
            tail_a.bpm, head_b.bpm
        );
        return Err(Refusal::NoFit);
    };

    if style.key_rule == KeyRule::Match && keys_clash(tail_a, head_b, speed) {
        info!(
            "smartmix: the keys ({:?} and {:?}) clash",
            tail_a.key, head_b.key
        );
        return Err(Refusal::KeysClash);
    }

    info!(
        "smartmix: mixing {:.1} BPM into {:.1} BPM from {:.1} s, {bars} bars, {cut_bars} bars of the outro left out",
        tail_a.bpm, head_b.bpm, plan.start
    );
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use analysis::tests::{RATE, add_snares, clicks};
    use key::{Key, Mode};
    use klang_dsp::End;

    const TRACK_SECONDS: f64 = 200.;

    fn song(bpm: f32) -> Vec<f32> {
        let mut mono = clicks(bpm, EXCERPT_SECONDS, 0.);
        add_snares(&mut mono, bpm);
        mono
    }

    fn tail_clip(bpm: f32) -> Clip {
        Clip {
            mono: song(bpm),
            rate: RATE,
            start: TRACK_SECONDS - EXCERPT_SECONDS as f64,
        }
    }

    fn head_clip(bpm: f32) -> Clip {
        Clip {
            mono: song(bpm),
            rate: RATE,
            start: 0.,
        }
    }

    fn keyed(tonic: u8, mode: Mode) -> EndBeats {
        EndBeats {
            key: Some(Key { tonic, mode }),
            ..EndBeats::fixture()
        }
    }

    #[test]
    fn click_tracks_at_124_and_126_bpm_make_a_whole_plan() {
        let tail = analyse(&tail_clip(124.), End::Tail, None).expect("tail grid");
        let head = analyse(&head_clip(126.), End::Head, None).expect("head grid");

        let plan = plan(&tail, &head, &Style::default()).expect("a plan");
        // Whole: every curve covers the length at the step, and is finite.
        let samples = (plan.length / plan.step).ceil() as usize + 1;
        for deck in [&plan.outgoing, &plan.incoming] {
            let curves = [
                &deck.volume,
                &deck.speed,
                &deck.high_db,
                &deck.mid_db,
                &deck.bass_db,
            ];
            for curve in curves {
                assert_eq!(curve.len(), samples);
                assert!(curve.iter().all(|v| v.is_finite()));
            }
        }
        // The mix starts inside A's excerpt, seconds into the track.
        let excerpt_start = TRACK_SECONDS - EXCERPT_SECONDS as f64;
        assert!(
            plan.start > excerpt_start && plan.start < TRACK_SECONDS,
            "start {}",
            plan.start
        );
        assert!(plan.entry >= 0. && plan.length > 0.);
    }

    #[test]
    fn far_apart_tempos_do_not_fit() {
        let slow = EndBeats {
            bpm: 90.,
            downbeats: (0..20).map(|i| i as f64 * 2.667).collect(),
            loudness_db: vec![-14.; 19],
            ..EndBeats::fixture()
        };
        let fast = EndBeats {
            bpm: 140.,
            downbeats: (0..20).map(|i| i as f64 * 1.714).collect(),
            loudness_db: vec![-14.; 19],
            ..EndBeats::fixture()
        };
        assert_eq!(plan(&slow, &fast, &Style::default()), Err(Refusal::NoFit));
    }

    #[test]
    fn the_key_rule_refuses_clashing_keys() {
        // C major against F# major: far apart on the wheel.
        let (a, b) = (keyed(0, Mode::Major), keyed(6, Mode::Major));
        assert!(keys_clash(&a, &b, 1.));
        assert!(!keys_clash(&a, &keyed(7, Mode::Major), 1.));
        assert!(!keys_clash(&a, &EndBeats::fixture(), 1.));
    }

    #[test]
    fn refusals_have_sentences() {
        assert_eq!(Refusal::KeysClash.to_string(), "the keys clash");
        assert_eq!(Untrusted::NoBeat.to_string(), "no steady beat");
    }
}
