//! A card that changes its rate between two songs leaves a gap: the engine says the lead
//! ended before the next one began, and a song asked for from silence begins late. What is
//! shown and what the person does in between is about the song that comes.

use super::*;
use crate::core::Kept;
use crate::{Pause, Queue};

/// `a`, `b` and `c` as a list: `a` plays, `b` follows it, and `a` has ended.
fn in_the_gap() -> (Run, Vec<Effect>) {
    let mut run = Run::new();
    run.step(Input::List {
        songs: vec![song("a"), song("b"), song("c")],
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    run.local("a");
    let a = run.id_of("a");
    run.engine(EngineEvent::Started { id: a.clone() });
    run.picked("b", Transition::Gapless);
    let effects = run.engine(EngineEvent::Ended { id: a });
    (run, effects)
}

/// The id of the song the queue is at.
fn queued(queue: &Queue) -> &str {
    let at = queue
        .entries()
        .iter()
        .find(|e| Some(e.key) == queue.playing());
    &at.expect("an entry").song.id
}

fn logged(effects: &[Effect]) -> Vec<&str> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Listen(song, _) => Some(song.id.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_song_coming_leads_as_soon_as_the_lead_ends() {
    let (mut run, effects) = in_the_gap();
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(queued(&run.core.queue()), "b");
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
    assert!(emitted(&effects).is_empty(), "{effects:?}");

    let b = run.id_of("b");
    let effects = run.engine(EngineEvent::Started { id: b.clone() });
    assert_eq!(emitted(&effects), [&Event::Playing(song("b"))]);
    let now = Effect::Scrobble(song("b"), Scrobble::NowPlaying);
    assert!(
        effects
            .iter()
            .any(|e| format!("{e:?}") == format!("{now:?}"))
    );
    assert_eq!(run.core.unheard(Some(&b)), None);
    assert_eq!(run.asks.len(), 2, "what follows b was not asked");
}

#[test]
fn a_skip_in_the_gap_goes_past_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let effects = run.step(Input::Skip);
    assert_eq!(queued(&run.core.queue()), "c");
    assert_eq!(fetched(&effects), ["c"]);
    assert!(logged(&effects).is_empty(), "b was never heard");
}

#[test]
fn a_stop_in_the_gap_waits_at_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let effects = run.step(Input::Stop);
    assert_eq!(queued(&run.core.queue()), "b");
    assert_eq!(run.core.queue().waits(), Some(0.0));
    assert!(logged(&effects).is_empty(), "b was never heard");
}

/// From silence nothing is named before it begins; over another song there is no gap in
/// what is shown.
#[test]
fn a_song_put_over_another_is_shown_before_it_begins() {
    let mut run = Run::new();
    run.playing("a");
    run.step(Input::Start {
        song: song("b"),
        how: Start::Cut,
    });
    run.local("b");
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
}

#[test]
fn a_seek_before_the_song_begins_is_where_it_stands() {
    let (mut run, _) = in_the_gap();
    run.step(Input::Sought(150.0));
    assert_eq!(run.core.unheard(None), Some((150.0, Some(200.0))));
    let effects = run.step(Input::Skip);
    assert!(logged(&effects).is_empty(), "b was never heard");
}

/// Between the engine's end of a song and the player hearing of it, the lead still sounds.
#[test]
fn a_lead_the_engine_no_longer_follows_stands_where_it_was() {
    let mut run = Run::new();
    run.playing("a");
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 199.0 });
    assert_eq!(run.core.unheard(None), Some((199.0, Some(200.0))));
}

/// The person jumps on in the gap and that song cannot be fetched: the one coming stays.
#[test]
fn a_jump_that_fails_in_the_gap_leaves_the_song_coming() {
    let (mut run, _) = in_the_gap();
    let last = run.core.queue().entries()[2].key;
    run.step(Input::Jump(last));
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("c")),
        why: "gone".into(),
    });
    assert_eq!(run.core.playing(None), Some(song("b")));
    assert_eq!(queued(&run.core.queue()), "b");
}

/// Back goes by where the song coming stands, not by what the engine still reports.
#[test]
fn back_well_into_the_song_coming_starts_it_over() {
    let (mut run, _) = in_the_gap();
    run.step(Input::Sought(150.0));
    let effects = run.step(Input::Back { position_s: 0.0 });
    assert_eq!(queued(&run.core.queue()), "b");
    assert!(
        effects.iter().any(|e| matches!(e, Effect::Seek(0.0))),
        "{effects:?}"
    );
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
}

// ── what follows is picked for one song ──────────────────────────────────────────────

/// Second the planned mix out of a song starts at.
const MIX_AT_S: f64 = 90.0;

fn transitions() -> [Transition; 2] {
    let plan = klang_dsp::Plan {
        pitch: None,
        start: MIX_AT_S,
        ..klang_dsp::Plan::crossfade(8.0, 8.0)
    };
    [Transition::Gapless, Transition::Plan(plan)]
}

fn listed(queue: &Queue) -> Vec<&str> {
    let entries = queue.entries().iter();
    entries.map(|entry| entry.song.id.as_str()).collect()
}

/// The song and the queued one of the last ask among `effects`.
fn asked(effects: &[Effect]) -> Option<(&str, &str)> {
    effects.iter().rev().find_map(|effect| match effect {
        Effect::Ask {
            current: Some(current),
            queued: Some(queued),
            ..
        } => Some((current.id.as_str(), queued.id.as_str())),
        _ => None,
    })
}

/// `a` to `d` as a list: `a` plays with `b` lined up.
fn lined_up(transition: &Transition) -> Run {
    let mut run = Run::new();
    run.step(Input::List {
        songs: ["a", "b", "c", "d"].map(song).to_vec(),
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    run.local("a");
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    run.picked("b", transition.clone());
    run
}

/// The person went on to `wanted` while `b`, on its way in, has not begun. The card begins
/// `b` before `wanted` is there: what follows is `wanted`'s own, never what was picked for
/// `b`.
fn overtaken(mut run: Run, transition: &Transition, wanted: &str, after: &str) {
    let b = run.id_of("b");
    let before = run.asks.len();
    run.engine(EngineEvent::Started { id: b });
    if run.asks.len() > before {
        run.picked(after, transition.clone());
    }

    run.local(wanted);
    let id = run.id_of(wanted);
    let effects = run.engine(EngineEvent::Started { id: id.clone() });
    assert_eq!(run.ids(), std::slice::from_ref(&id), "{transition:?}");
    assert_eq!(asked(&effects), Some((wanted, after)), "{transition:?}");

    run.picked(after, transition.clone());
    assert_eq!(run.ids(), [id, run.id_of(after)]);
    assert_eq!(queued(&run.core.queue()), wanted);
}

#[test]
fn a_skip_in_the_gap_takes_no_follow_up_picked_for_the_song_passed() {
    for transition in transitions() {
        let mut run = lined_up(&transition);
        let a = run.id_of("a");
        run.engine(EngineEvent::Ended { id: a });
        run.step(Input::Skip);
        assert_eq!(listed(&run.core.queue()), ["a", "b", "c", "d"]);
        overtaken(run, &transition, "c", "d");
    }
}

#[test]
fn two_quick_skips_take_no_follow_up_picked_for_the_song_passed() {
    for transition in transitions() {
        let mut run = lined_up(&transition);
        run.step(Input::Skip);
        run.step(Input::Skip);
        assert_eq!(listed(&run.core.queue()), ["a", "b", "c", "d"]);
        overtaken(run, &transition, "c", "d");
    }
}

#[test]
fn a_jump_in_the_gap_takes_no_follow_up_picked_for_the_song_passed() {
    for transition in transitions() {
        let mut run = lined_up(&transition);
        let a = run.id_of("a");
        run.engine(EngineEvent::Ended { id: a });
        let third = run.core.queue().entries()[2].key;
        run.step(Input::Jump(third));
        assert_eq!(listed(&run.core.queue()), ["a", "b", "c", "d"]);
        overtaken(run, &transition, "c", "d");
    }
}

#[test]
fn a_new_list_in_the_gap_takes_no_follow_up_picked_for_the_song_passed() {
    for transition in transitions() {
        let mut run = lined_up(&transition);
        let a = run.id_of("a");
        run.engine(EngineEvent::Ended { id: a });
        run.step(Input::List {
            songs: vec![song("x"), song("y")],
            at: 0,
            how: Start::Cut,
            pause: Pause::Keep,
        });
        assert_eq!(listed(&run.core.queue()), ["x", "y"]);
        overtaken(run, &transition, "x", "y");
    }
}

/// Skipped on while `b` begins: `d`, picked behind `b`, waits for `c`.
fn picked_while_making_way() -> Run {
    let mut run = lined_up(&Transition::Gapless);
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a });
    run.step(Input::Skip);
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });
    run.picked("d", Transition::Gapless);
    assert!(!in_scene(&run, "d"), "{:?}", run.ids());
    run
}

fn in_scene(run: &Run, track: &str) -> bool {
    let scene = run.scene.as_ref().expect("a scene was set");
    scene.sources.iter().any(|source| source.track.id == track)
}

#[test]
fn a_song_slow_to_come_is_not_overtaken_by_a_follow_up() {
    let mut run = picked_while_making_way();
    let b = run.id_of("b");
    run.engine(EngineEvent::Ended { id: b });
    run.local("c");
    assert_eq!(run.ids(), [run.id_of("c")]);
    assert_eq!(queued(&run.core.queue()), "c");
}

/// The song gone to cannot be fetched: the one that began meanwhile gets its follow-up.
#[test]
fn the_song_left_on_gets_a_follow_up_when_the_one_gone_to_fails() {
    let mut run = picked_while_making_way();
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("c")),
        why: "gone".into(),
    });
    assert!(
        in_scene(&run, "b") && in_scene(&run, "d"),
        "{:?}",
        run.ids()
    );
}

// ── resuming from silence ────────────────────────────────────────────────────────────

const WAITS_S: f64 = 120.0;

/// `a` comes back waiting at [`WAITS_S`], is asked for and placed, and has not begun.
fn resumed() -> Run {
    let mut run = Run::new();
    run.step(Input::Restore(Kept {
        songs: vec![song("a"), song("b")],
        at: Some(0),
        position_s: WAITS_S,
        ..Kept::default()
    }));
    run.step(Input::Resumed);
    run.local("a");
    run
}

/// The status names the song at once, with the second it goes on at: nothing shows 0:00.
#[test]
fn a_queue_resumed_from_silence_names_its_song_and_second_before_it_begins() {
    let run = resumed();
    assert_eq!(run.core.named(None), Some(song("a")));
    assert_eq!(run.core.unheard(None), Some((WAITS_S, Some(200.0))));
    let start_s = run.scene.as_ref().expect("a scene").sources[0].start_s;
    assert_eq!(start_s, WAITS_S);
}

#[test]
fn a_song_from_its_start_is_named_only_once_it_begins() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: Start::Cut,
    });
    run.local("a");
    assert_eq!(run.core.named(None), None);
}

#[test]
fn a_seek_before_a_resumed_song_begins_is_where_it_stands() {
    let mut run = resumed();
    run.step(Input::Sought(30.0));
    assert_eq!(run.core.unheard(None), Some((30.0, Some(200.0))));
    run.step(Input::Stop);
    assert_eq!(run.core.queue().waits(), Some(30.0));
}

/// Back goes by the second shown, not by the engine's, which plays nothing yet.
#[test]
fn back_while_a_song_resumes_starts_it_over() {
    let mut run = lined_up(&Transition::Gapless);
    run.step(Input::Skip);
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b.clone() });
    run.step(Input::Position {
        id: b,
        seconds: WAITS_S,
    });
    run.step(Input::Stop);
    run.step(Input::Resumed);
    run.local("b");

    run.step(Input::Back { position_s: 0.0 });
    assert_eq!(queued(&run.core.queue()), "b");
    assert_eq!(run.core.unheard(None), Some((0.0, Some(200.0))));
}
