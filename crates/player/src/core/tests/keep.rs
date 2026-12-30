//! The queue waiting: after a restart, a stop or a scene it goes on where it was.

use klang_engine::Event as EngineEvent;

use super::{Run, fetched, path, song, voice};
use crate::core::{Effect, Input, Kept, Piece};
use crate::mixer::{Made, Transition};
use klang_navidrome::Scrobble;

fn kept(ids: &[&str], at: usize, position_s: f64) -> Kept {
    Kept {
        songs: ids.iter().map(|id| song(id)).collect(),
        at: Some(at),
        position_s,
        ..Kept::default()
    }
}

impl Run {
    /// Second the only song in the scene starts at.
    fn starts_at(&self) -> f64 {
        self.scene.as_ref().expect("a scene was set").sources[0].start_s
    }
}

#[test]
fn a_restored_queue_waits_silently_and_goes_on_where_it_was() {
    let mut run = Run::new();
    let effects = run.step(Input::Restore(kept(&["a", "b", "c"], 1, 63.0)));
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(run.order(), "a [b] c");
    assert_eq!(run.core.queue().waits(), Some(63.0));
    assert_eq!(run.core.playing(None), None);

    let effects = run.step(Input::Resumed);
    assert_eq!(fetched(&effects), ["b"]);
    run.local("b");
    assert_eq!(run.starts_at(), 63.0);
    assert_eq!(run.core.queue().waits(), None);

    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id });

    // Only this once: going back begins at the beginning.
    run.step(Input::Back { position_s: 1.0 });
    run.local("a");
    assert_eq!(run.starts_at(), 0.0);
}

#[test]
fn another_song_than_the_waiting_one_begins_at_its_start() {
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a", "b"], 0, 63.0)));
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.local("b");
    assert_eq!(run.starts_at(), 0.0);
    assert_eq!(run.core.queue().waits(), None);
}

#[test]
fn a_queue_stopped_or_under_a_scene_waits_where_it_was() {
    for input in [
        Input::Stop,
        Input::Scene {
            parts: vec![voice("x", 1.0)],
            fade_s: 1.0,
        },
    ] {
        let mut run = Run::new();
        run.list(&["a", "b"]);
        let id = run.id_of("a");
        run.step(Input::Position {
            id: id.clone(),
            seconds: 90.0,
        });
        run.step(Input::Position { id, seconds: 40.0 });
        run.step(input);
        run.local("x");
        // Not the furthest second heard: the person had gone back.
        assert_eq!(run.core.queue().waits(), Some(40.0));
        assert_eq!(run.core.kept().position_s, 40.0);
    }
}

#[test]
fn resuming_a_scene_leaves_the_waiting_queue() {
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a"], 0, 63.0)));
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    let effects = run.step(Input::Resumed);
    assert!(fetched(&effects).is_empty(), "{effects:?}");
}

#[test]
fn what_is_kept_is_the_order_and_the_second_playing() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 12.0 });
    assert_eq!(run.core.kept(), kept(&["a", "b"], 0, 12.0));

    // Played to its end: nothing waits in the middle of a song.
    let ask = *run.asks.last().unwrap();
    run.step(Input::Picked {
        ask,
        song: song("b"),
        path: path("b"),
        transition: Transition::Gapless,
        made: Made::Gapless,
    });
    let b = run.id_of("b");
    run.engine(EngineEvent::Started { id: b });
    assert_eq!(run.core.kept(), kept(&["a", "b"], 1, 0.0));
}

#[test]
fn a_queue_already_playing_is_not_replaced_by_the_kept_one() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.step(Input::Restore(kept(&["x"], 0, 1.0)));
    assert_eq!(run.order(), "[a]");
    let effects = run.step(Input::Resumed);
    assert!(!effects.iter().any(|e| matches!(e, Effect::Fetch(_))));
}

#[test]
fn the_waiting_second_belongs_to_its_song_only() {
    // Another song is asked for while the waiting one is still on its way.
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a", "b"], 0, 63.0)));
    run.step(Input::Resumed);
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.local("b");
    assert_eq!(run.starts_at(), 0.0);

    // The waiting one cannot be fetched: the next begins at its start.
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a", "b"], 0, 63.0)));
    run.step(Input::Resumed);
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("a")),
        why: "gone".into(),
    });
    run.picked("b", Transition::Gapless);
    assert_eq!(run.starts_at(), 0.0);
}

#[test]
fn play_after_the_end_plays_the_last_song_again() {
    let mut run = Run::new();
    run.list(&["a"]);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a.clone() });
    run.step(Input::Resumed);
    assert_ne!(run.id_of("a"), a, "nothing was placed");
    assert_eq!(run.order(), "[a]");
    assert_eq!(run.starts_at(), 0.0);
}

/// A run whose queue `ids` waits at second 63 of its first song, which is being fetched.
fn resuming(ids: &[&str]) -> Run {
    resuming_at(ids, 63.0)
}

fn resuming_at(ids: &[&str], position_s: f64) -> Run {
    let mut run = Run::new();
    run.step(Input::Restore(kept(ids, 0, position_s)));
    run.step(Input::Resumed);
    run
}

#[test]
fn the_chooser_s_song_does_not_take_over_the_waiting_second() {
    // Passed over while it was still on its way.
    let mut run = resuming(&["a"]);
    run.step(Input::Skip);
    run.picked("b", Transition::Gapless);
    assert_eq!(run.starts_at(), 0.0);

    // Stopped, then something else follows.
    let mut run = resuming(&["a"]);
    run.step(Input::Stop);
    run.step(Input::Choose(vec![song("c")]));
    run.picked("c", Transition::Gapless);
    assert_eq!(run.starts_at(), 0.0);
}

#[test]
fn the_second_is_kept_until_the_song_is_there() {
    let run = resuming(&["a"]);
    assert_eq!(run.core.kept().position_s, 63.0, "closed while it loads");

    let mut run = resuming(&["a"]);
    run.step(Input::Stop);
    assert_eq!(
        run.core.queue().waits(),
        Some(63.0),
        "stopped while it loads"
    );

    // The server is away; later it is back.
    let mut run = resuming(&["a"]);
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("a")),
        why: "away".into(),
    });
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    assert_eq!(run.core.kept().position_s, 63.0, "not fetched");
    run.step(Input::Resumed);
    run.local("a");
    assert_eq!(run.starts_at(), 63.0);
}

#[test]
fn a_spoiled_file_fetched_again_goes_on_where_it_waited() {
    let mut run = resuming(&["a"]);
    run.local("a");
    let id = run.id_of("a");
    run.engine(EngineEvent::Failed {
        id,
        why: "not a flac".into(),
    });
    run.local("a");
    assert_eq!(run.starts_at(), 63.0);
}

#[test]
fn the_queue_goes_on_after_a_scene_was_ended() {
    let none = || Input::Scene {
        parts: Vec::new(),
        fade_s: 1.0,
    };
    let mut run = Run::new();
    run.list(&["a"]);
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 40.0 });
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.local("x");
    run.step(none());
    run.step(Input::Resumed);
    assert_eq!(run.core.playing(None), None);
    assert_eq!(run.starts_at(), 40.0);

    // No voice ever sounded: the song plays on, so nothing waits.
    let mut run = Run::new();
    run.list(&["a"]);
    let id = run.id_of("a");
    run.step(Input::Position {
        id: id.clone(),
        seconds: 40.0,
    });
    run.step(none());
    assert_eq!(run.core.queue().waits(), None);
    run.step(Input::Position { id, seconds: 90.0 });
    assert_eq!(run.core.kept().position_s, 90.0);
}

/// The song `a` (200 s) is heard up to each of `seconds`, then stopped: the seconds logged
/// and whether it counted as played.
fn hear(run: &mut Run, seconds: &[f64]) -> (f64, bool) {
    let id = run.id_of("a");
    for at in seconds {
        run.step(Input::Position {
            id: id.clone(),
            seconds: *at,
        });
    }
    let effects = run.step(Input::Stop);
    let logged = effects.iter().find_map(|effect| match effect {
        Effect::Listen(_, seconds, _) => Some(*seconds),
        _ => None,
    });
    let played = effects
        .iter()
        .any(|effect| matches!(effect, Effect::Scrobble(_, Scrobble::Played)));
    (logged.expect("nothing logged"), played)
}

#[test]
fn a_song_gone_on_with_counts_only_what_is_heard_of_it_now() {
    let mut run = Run::new();
    run.list(&["a"]);
    assert_eq!(hear(&mut run, &[200.0]), (200.0, true));

    run.step(Input::Resumed);
    assert_eq!(hear(&mut run, &[201.0]), (1.0, false), "counted twice");
}

#[test]
fn a_song_gone_on_with_and_begun_anew_counts_whole() {
    let mut run = resuming_at(&["a"], 180.0);
    run.local("a");
    assert_eq!(hear(&mut run, &[181.0, 0.0, 200.0]), (200.0, true));
}

/// Closing does not tell the server of the song it cuts off, so the next run does: at its
/// end it was heard past the half, whatever part of it fell into this run.
#[test]
fn a_song_heard_over_a_restart_counts_as_played() {
    let mut run = resuming_at(&["a"], 150.0);
    run.local("a");
    assert_eq!(hear(&mut run, &[200.0]), (50.0, true));
}

#[test]
fn a_queue_nothing_of_was_played_yet_goes_on_with_its_first_song() {
    let mut run = Run::new();
    run.step(Input::Restore(Kept {
        at: None,
        ..kept(&["a", "b"], 0, 0.0)
    }));
    run.step(Input::Resumed);
    run.local("a");
    assert_eq!(run.order(), "[a] b");
}

/// The queue `a b`, its `a` at 40 s, and a mode that wants to sing `x`.
fn under_a_scene() -> Run {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 40.0 });
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run
}

#[test]
fn back_to_the_queue_its_song_takes_over_from_the_voices() {
    let mut run = under_a_scene();
    run.local("x");
    assert_eq!(run.core.queue().waits(), Some(40.0));

    let effects = run.step(Input::ToQueue { fade_s: 1.5 });
    assert_eq!(run.starts_at(), 40.0);
    assert_eq!(run.scene.as_ref().unwrap().glide_s, 1.5);
    assert_eq!(run.core.queue().waits(), None);
    // A pause stays: only the person ends it.
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Resume))
    );
}

#[test]
fn back_to_the_queue_voices_still_loading_never_sing() {
    let mut run = under_a_scene();
    let a = run.id_of("a");
    let asked = run.asks.len();
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.local("x");
    assert_eq!(run.ids(), [a]);
    // Its song plays on, and the next one is prepared again.
    assert_eq!(run.asks.len(), asked + 1);
    assert_eq!(run.core.queue().waits(), None);
}

#[test]
fn back_to_a_silent_queue_nothing_begins() {
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a", "b"], 0, 63.0)));
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.local("x");
    assert!(run.scene.is_none());
    run.step(Input::Resumed);
    run.local("a");
    assert_eq!(run.starts_at(), 63.0);
}

#[test]
fn without_a_queue_the_voices_glide_out() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.local("x");
    run.step(Input::ToQueue { fade_s: 1.5 });
    assert!(run.ids().is_empty());
}

#[test]
fn back_to_the_queue_means_nothing_without_a_scene() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: crate::Start::Cut,
    });
    // Still on its way: it comes all the same.
    assert!(run.step(Input::ToQueue { fade_s: 1.5 }).is_empty());
    run.local("a");
    assert_eq!(run.starts_at(), 0.0);
}

#[test]
fn the_voices_do_not_wait_for_a_song_that_cannot_load() {
    let mut run = Run::new();
    run.step(Input::Restore(kept(&["a"], 0, 63.0)));
    // Asked for, so that leaving brings it; a silent queue would stay silent.
    let effects = run.step(Input::Resumed);
    assert_eq!(fetched(&effects), ["a"]);
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.local("x");
    run.step(Input::ToQueue { fade_s: 1.5 });
    assert!(run.ids().is_empty());
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("a")),
        why: "no server".into(),
    });
    // The server is there again.
    run.step(Input::Resumed);
    run.local("a");
    assert_eq!(run.starts_at(), 63.0);
}

#[test]
fn a_song_asked_for_before_the_scene_still_comes() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.local("b");
    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id });
    assert_eq!(run.core.playing(None).map(|song| song.id), Some("b".into()));
}

#[test]
fn a_queue_played_to_its_end_does_not_begin_again() {
    let mut run = Run::new();
    run.list(&["a"]);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    run.step(Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    });
    run.local("x");
    run.step(Input::ToQueue { fade_s: 1.5 });
    assert!(run.ids().is_empty());
}

fn sing_x() -> Input {
    Input::Scene {
        parts: vec![voice("x", 1.0)],
        fade_s: 1.0,
    }
}

#[test]
fn an_album_put_on_before_the_scene_still_comes() {
    // Back before any voice sounds, or after: either way the album was asked for.
    for voices in [false, true] {
        let mut run = Run::new();
        run.step(Input::List {
            songs: vec![song("a"), song("b")],
            at: 0,
            how: crate::Start::Cut,
            pause: crate::Pause::End,
        });
        // A mode sends its scene again and again.
        run.step(sing_x());
        run.step(sing_x());
        if voices {
            run.local("x");
        }
        run.step(Input::ToQueue { fade_s: 1.5 });
        run.local("a");
        assert!(run.ids().contains(&run.id_of("a")), "voices: {voices}");
    }
}

#[test]
fn the_next_song_follows_one_that_ended_under_a_loading_scene() {
    let mut run = under_a_scene();
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    let effects = run.step(Input::ToQueue { fade_s: 1.5 });
    assert_eq!(fetched(&effects), ["b"]);
    assert_eq!(run.order(), "a [b]");
    run.local("b");
    assert_eq!(run.starts_at(), 0.0);
}

#[test]
fn the_radio_follows_the_last_song_that_ended_under_a_loading_scene() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.step(sing_x());
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    let effects = run.step(Input::ToQueue { fade_s: 1.5 });
    // The radio goes by the song that ended: without it, it finds nothing.
    assert_eq!(played_before(&effects), Some("a".into()));
    run.picked("r", Transition::Gapless);
    assert_eq!(run.order(), "a [r]");
}

#[test]
fn what_was_asked_before_a_scene_gives_way_to_a_later_stop() {
    let mut run = Run::new();
    run.step(Input::Start {
        song: song("a"),
        how: crate::Start::Cut,
    });
    run.step(sing_x());
    run.step(Input::Stop);
    run.step(sing_x());
    let effects = run.step(Input::ToQueue { fade_s: 1.5 });
    assert!(fetched(&effects).is_empty(), "{effects:?}");
    run.local("a");
    assert!(run.ids().is_empty());
}

/// The last song the chooser was told of.
fn played_before(effects: &[Effect]) -> Option<String> {
    effects.iter().find_map(|effect| match effect {
        Effect::Ask { history, .. } => history.last().map(|song| song.id.clone()),
        _ => None,
    })
}

/// `a` plays, `b` was tapped and a scene of `parts` came before it was there; then `a` ends.
fn tapped_under_a_scene(parts: Vec<crate::Part>) -> Run {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.step(Input::Scene { parts, fade_s: 1.0 });
    run.step(Input::FetchFailed {
        piece: Piece::Song(song("x")),
        why: "gone".into(),
    });
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    run
}

#[test]
fn a_song_tapped_before_a_scene_without_voices_comes_next() {
    for parts in [Vec::new(), vec![voice("x", 1.0)]] {
        let mut run = tapped_under_a_scene(parts);
        run.local("b");
        assert_eq!(run.ids(), [run.id_of("b")]);
        assert_eq!(run.order(), "a [b] c");
    }
}

#[test]
fn a_wish_fulfilled_does_not_come_again_after_a_later_scene() {
    let mut run = tapped_under_a_scene(Vec::new());
    run.local("b");
    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id });
    run.picked("c", Transition::Gapless);
    let id = run.id_of("c");
    run.engine(EngineEvent::Started { id });
    run.step(Input::Scene {
        parts: vec![voice("y", 1.0)],
        fade_s: 1.0,
    });
    let effects = run.step(Input::ToQueue { fade_s: 1.5 });
    assert!(fetched(&effects).is_empty(), "{effects:?}");
    assert_eq!(run.order(), "a b [c]");
    assert!(run.ids().contains(&run.id_of("c")));
}

#[test]
fn an_album_put_on_out_of_a_pause_ends_it_after_the_scene_too() {
    let put_on = |paused_again: bool| {
        let mut run = Run::new();
        run.step(Input::Paused);
        run.step(Input::List {
            songs: vec![song("a")],
            at: 0,
            how: crate::Start::Cut,
            pause: crate::Pause::End,
        });
        run.step(sing_x());
        if paused_again {
            run.step(Input::Paused);
        }
        run.step(Input::ToQueue { fade_s: 1.5 });
        let effects = run.local("a");
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Resume))
    };
    assert!(put_on(false));
    assert!(!put_on(true), "the person paused in the mode");
}

#[test]
fn the_next_song_on_its_way_before_the_scene_still_comes() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    run.step(sing_x());
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.local("b");
    assert_eq!(run.order(), "a [b]");
    assert_eq!(run.ids(), [run.id_of("b")]);
}

/// The chooser may take seconds: until it answers, what comes stays owed.
#[test]
fn the_radio_still_comes_after_a_second_scene() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.step(sing_x());
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.step(sing_x());
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.picked("r", Transition::Gapless);
    assert_eq!(run.ids(), [run.id_of("r")]);
}

#[test]
fn nothing_more_to_come_does_not_drop_the_song_tapped() {
    let mut run = Run::new();
    run.step(Input::List {
        songs: vec![song("a"), song("b")],
        at: 0,
        how: crate::Start::Cut,
        pause: crate::Pause::End,
    });
    run.local("a");
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.step(sing_x());
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.local("b");
    assert_eq!(run.ids(), [run.id_of("b")]);
}

#[test]
fn skipping_the_last_song_before_a_scene_still_counts() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.step(Input::Skip);
    run.step(sing_x());
    run.step(Input::ToQueue { fade_s: 1.5 });
    run.picked("r", Transition::Gapless);
    assert_eq!(run.order(), "a [r]");
    assert_eq!(run.ids(), [run.id_of("r")]);
}
