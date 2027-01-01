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
mod way_back;

use std::fmt;

use klang_dsp::{Plan, WayBack};
use log::info;

pub use analysis::{
    Clip, Doubt, EXCERPT_SECONDS, Heard, SongBeats, Untrusted, analyse, heard, whole,
};
pub use key::{Key, Mode};
pub use onbeat::{next_bar, next_beat, plan_from};
pub use record::EndBeats;
pub use style::Style;

use plan::Planned;
use style::KeyRule;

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

/// Whether the songs' own keys clash; unknown keys never do. The engine keeps each song's
/// pitch at any tempo.
fn keys_clash(tail: &EndBeats, head: &EndBeats) -> bool {
    let (Some(a), Some(b)) = (tail.key, head.key) else {
        return false;
    };
    !a.mixes_with(b)
}

/// Seconds of the next song left at least once its tempo or pitch is its own again: its own
/// mix at the end is planned for its own.
pub const END_ROOM_S: f64 = 30.0;

/// The pitch of the next song where it is moved: by a semitone, if both keys are known and
/// it mixes only so.
fn pitch(playing: Option<Key>, next: Option<Key>, mix_s: f64) -> Option<WayBack> {
    let by = next?.shift_onto(playing?)?;
    Some(way_back::pitch_back(by, mix_s))
}

/// The plan for mixing out of `tail_a` into `head_b`. `plan.start` is
/// seconds into A, `plan.entry` seconds into B. `next_s` is how long B is, where known.
pub fn plan(
    tail_a: &EndBeats,
    head_b: &EndBeats,
    style: &Style,
    next_s: Option<f64>,
) -> Result<Plan, Refusal> {
    let Some(Planned {
        mut plan,
        bars,
        cut_bars,
    }) = plan::plan(tail_a, head_b, style)
    else {
        info!(
            "smartmix: {:.1} BPM and {:.1} BPM do not line up within the tempo limits",
            tail_a.bpm, head_b.bpm
        );
        return Err(Refusal::NoFit);
    };

    // Too short to find its pitch again: not moved, so the key rule counts it as it is.
    let entry = plan.entry;
    let back = |way: &WayBack| next_s.is_none_or(|s| entry + way.end_s() <= s - END_ROOM_S);
    plan.pitch = pitch(tail_a.key, head_b.key, plan.length).filter(back);
    if style.key_rule == KeyRule::Match && plan.pitch.is_none() && keys_clash(tail_a, head_b) {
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

        let plan = plan(&tail, &head, &Style::default(), None).expect("a plan");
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
        assert_eq!(
            plan(&slow, &fast, &Style::default(), None),
            Err(Refusal::NoFit)
        );
    }

    #[test]
    fn the_key_rule_refuses_clashing_keys() {
        // C major against F# major: far apart on the wheel.
        let (a, b) = (keyed(0, Mode::Major), keyed(6, Mode::Major));
        assert!(keys_clash(&a, &b));
        assert!(!keys_clash(&a, &keyed(7, Mode::Major)));
        assert!(!keys_clash(&a, &EndBeats::fixture()));
    }

    /// The keys on top of grids that line up.
    fn keyed_pair(playing: Option<u8>, next: Option<u8>) -> (EndBeats, EndBeats) {
        let grid = |clip: Clip, end, tonic: Option<u8>| EndBeats {
            key: tonic.map(|tonic| Key {
                tonic,
                mode: Mode::Major,
            }),
            ..analyse(&clip, end, None).expect("a grid")
        };
        (
            grid(tail_clip(124.), End::Tail, playing),
            grid(head_clip(126.), End::Head, next),
        )
    }

    #[test]
    fn a_clash_a_semitone_resolves_moves_the_next_song() {
        let strict = Style {
            key_rule: KeyRule::Match,
            ..Style::default()
        };
        // B major into C major: up one.
        let (tail, head) = keyed_pair(Some(0), Some(11));

        let plan = plan(&tail, &head, &strict, None).expect("no clash left");

        let way = plan.pitch.expect("moved");
        assert!((f64::from(way.from) - 2f64.powf(1. / 12.)).abs() < 1e-6);
        assert_eq!(way.speed(plan.length), f64::from(way.from));
        assert_eq!(way.speed(way.end_s()), 1.);
    }

    #[test]
    fn nothing_moves_where_it_does_not_help_or_a_key_is_unknown() {
        // D major into C major stays two fifths off either way.
        for (playing, next) in [
            (Some(0), Some(2)),
            (Some(0), Some(7)),
            (None, Some(11)),
            (Some(0), None),
        ] {
            let (tail, head) = keyed_pair(playing, next);

            let plan = plan(&tail, &head, &Style::default(), None).expect("a plan");

            assert_eq!(plan.pitch, None, "{playing:?} {next:?}");
        }
    }

    /// Too short to be back at its own pitch before its end: not moved, and then the key
    /// rule counts as for any clash.
    #[test]
    fn a_next_song_too_short_to_find_its_pitch_is_not_moved() {
        let strict = Style {
            key_rule: KeyRule::Match,
            ..Style::default()
        };
        let (tail, head) = keyed_pair(Some(0), Some(11));
        let planned = |style, seconds| plan(&tail, &head, style, Some(seconds));

        let any = Style::default();
        let loose = planned(&any, 40.).expect("a plan");
        assert_eq!(loose.pitch, None);
        assert_eq!(planned(&strict, 40.), Err(Refusal::KeysClash));
        assert!(planned(&strict, 200.).expect("a plan").pitch.is_some());
    }

    #[test]
    fn refusals_have_sentences() {
        assert_eq!(Refusal::KeysClash.to_string(), "the keys clash");
        assert_eq!(Untrusted::NoBeat.to_string(), "no steady beat");
    }
}
