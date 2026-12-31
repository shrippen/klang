//! A next song whose key clashes comes in moved by a semitone and finds its own pitch again
//! after the mix.
//!
//! ```text
//!  "a" C ──▶ skip ──▶ "b" (B) heard as C ━━ mix ━━ back to B
//!                     the next mix goes by what "b" sounds as
//! ```

use klang_dsp::{Plan, WayBack};
use klang_engine::{Event as EngineEvent, Source};
use klang_smartmix::{EndBeats, Key, Mode, SongBeats};

use super::super::{Effect, Input, Run, emitted};
use super::{AT_S, BAR_S, analysed, grid, head, known, listed, on_bar, seen, source};
use crate::Event;
use crate::mixer::{Made, Transition};

const C: u8 = 0;
const G: u8 = 7;
const B: u8 = 11;

fn key(tonic: u8) -> Option<Key> {
    Some(Key {
        tonic,
        mode: Mode::Major,
    })
}

fn grid_in(tonic: u8) -> SongBeats {
    SongBeats {
        keys: vec![key(tonic); 20],
        ..grid(BAR_S, 100)
    }
}

fn head_in(tonic: u8) -> EndBeats {
    EndBeats {
        key: key(tonic),
        ..head(BAR_S)
    }
}

/// The semitones the pitch of `source` starts at; none as it is.
fn moved(source: &Source) -> Option<i8> {
    let way = source.pitch_back?;
    Some((12.0 * way.from.log2()).round() as i8)
}

fn made(run: &Run) -> Made {
    run.core.next().expect("a next song").1
}

/// "a" in C, "b" in B, skipped onto the bar.
fn skipped() -> Run {
    let mut run = listed();
    analysed(&mut run, grid_in(C), head_in(B));
    run.step(Input::Skip);
    assert!(on_bar(&run, 12.0), "{:?}", run.scene);
    run
}

/// And "b" leads, "a" gone.
fn leading() -> (Run, String) {
    let mut run = skipped();
    let (a, b) = (run.id_of("a"), source(&run, "b").id);
    run.engine(EngineEvent::Started { id: b.clone() });
    run.engine(EngineEvent::Ended { id: a });
    (run, b)
}

#[test]
fn a_skip_onto_a_clashing_key_moves_the_next_song_and_says_so() {
    let run = skipped();

    assert_eq!(moved(&source(&run, "b")), Some(1));
    assert_eq!(moved(&source(&run, "a")), None);
    assert_eq!(made(&run), Made::HereShifted { semitones: 1 });
}

#[test]
fn a_seek_leaves_the_song_at_its_own_pitch() {
    let (mut run, b) = leading();
    let lead = |run: &Run| run.core.scene.iter().find(|s| s.id == b).map(moved);
    assert_eq!(lead(&run), Some(Some(1)));

    run.step(Input::Sought(30.0));

    assert_eq!(lead(&run), Some(None));
}

/// "b" is heard in C: G mixes with that as it is, though it would clash with its own B.
#[test]
fn a_skip_from_a_moved_song_goes_by_the_key_that_sounds() {
    let (mut run, b) = leading();
    run.picked("c", Transition::Gapless);
    run.step(Input::Beats(crate::core::Found::Grid(
        "b".into(),
        Some(grid_in(B)),
    )));
    run.step(Input::Beats(crate::core::Found::Head(
        "c".into(),
        Some(head_in(G)),
    )));
    run.step(Input::Position {
        id: b,
        seconds: 1.0,
    });

    run.step(Input::Skip);

    assert!(run.core.skip_waits(), "{:?}", run.scene);
    assert_eq!(moved(&source(&run, "c")), None);
}

/// A mix planned for the song's end, the next one moved by `by`.
fn planned(by: f32) -> Transition {
    let mut plan = Plan::crossfade(8.0, 8.0);
    plan.start = 180.0;
    plan.pitch = Some(WayBack {
        from: 2f32.powf(by / 12.0),
        begin_s: 8.0,
        length_s: 20.0,
        ease_s: 4.0,
    });
    Transition::Plan(plan)
}

#[test]
fn a_planned_mix_moves_the_next_song_and_a_gapless_change_does_not() {
    let mut run = Run::new();
    run.playing("a");

    run.picked("b", planned(-1.0));
    assert_eq!(moved(&source(&run, "b")), Some(-1));

    // The same pick planned anew.
    run.picked("b", Transition::Gapless);
    assert_eq!(moved(&source(&run, "b")), None);
}

/// Planned from "b"'s own key, a mix that starts while "b" is still moved would not fit.
#[test]
fn a_mix_planned_into_the_way_back_of_the_pitch_is_a_crossfade() {
    let (mut run, _) = leading();
    let mut early = Plan::crossfade(8.0, 8.0);
    early.start = 15.0;

    let effects = run.picked("c", Transition::Plan(early));

    let Event::Next(_, made) = emitted(&effects)[0] else {
        panic!("no next: {effects:?}");
    };
    assert!(matches!(made, Made::Crossfade { .. }), "{made:?}");
}

/// Too short to be back at its own pitch well before its end: it comes as it is.
#[test]
fn a_short_song_is_not_moved() {
    let mut run = Run::new();
    run.playing("a");
    let ask = *run.asks.last().expect("the chooser was asked");
    let short = crate::Song {
        duration_s: 40,
        ..super::super::song("b")
    };

    let effects: Vec<Effect> = run.step(Input::Picked {
        ask,
        song: short,
        path: "b.flac".into(),
        transition: planned(1.0),
        made: Made::HereShifted { semitones: 1 },
    });

    assert!(
        emitted(&effects)
            .iter()
            .any(|event| matches!(event, Event::Next(_, Made::Here))),
        "{effects:?}"
    );
    assert_eq!(moved(&source(&run, "b")), None);
}

/// Without a key known, or one that mixes, nothing moves.
#[test]
fn songs_that_mix_or_whose_key_is_unknown_are_not_moved() {
    let run = {
        let mut run = known();
        seen(&mut run, AT_S);
        run.step(Input::Skip);
        run
    };

    assert_eq!(moved(&source(&run, "b")), None);
    assert_eq!(made(&run), Made::Here);
}
