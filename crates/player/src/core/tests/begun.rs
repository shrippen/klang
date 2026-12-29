//! Queues the person left before their end: laid aside, taken up again, dropped.

use std::time::Duration;

use klang_engine::Event as EngineEvent;
use klang_navidrome::{Scrobble, Song};

use super::{Run, fetched, song, voice};
use crate::Start;
use crate::core::{Begun, Effect, Guests, Input, Kept, Pause, Piece, What};
use crate::mixer::Transition;

impl Run {
    /// The person puts these on, from the one at `at`, and it sounds up to `seconds`.
    fn put_on(&mut self, songs: &[Song], at: usize, seconds: f64) {
        self.step(Input::PutOn {
            songs: songs.to_vec(),
            at,
            guests: Guests::Never,
        });
        self.hear(&songs[at].id, seconds);
    }

    /// The song's file comes, it begins and is heard up to `seconds`.
    fn hear(&mut self, id: &str, seconds: f64) {
        self.local(id);
        let id = self.id_of(id);
        self.engine(EngineEvent::Started { id: id.clone() });
        self.step(Input::Position { id, seconds });
    }

    /// The queues laid aside: "song second" each.
    fn aside(&self) -> Vec<String> {
        let one = |begun: &Begun| {
            let song = begun.song().expect("it waits at a song");
            format!("{} {}", song.id, begun.position_s())
        };
        self.core.begun().iter().map(one).collect()
    }
}

fn songs(ids: &[&str]) -> Vec<Song> {
    ids.iter().map(|id| song(id)).collect()
}

fn album(id: &str, songs: &[&str]) -> Vec<Song> {
    let of = |name: &&str| Song {
        album_id: id.into(),
        ..song(name)
    };
    songs.iter().map(of).collect()
}

#[test]
fn a_queue_left_is_laid_aside_and_taken_up_where_it_was() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b", "c"]), 1, 63.0);
    run.put_on(&songs(&["x", "y"]), 0, 40.0);
    assert_eq!(run.aside(), ["b 63"]);

    let id = run.core.begun()[0].id;
    let effects = run.step(Input::TakeUp(id));
    assert!(fetched(&effects).is_empty(), "its file is there");
    assert_eq!(run.order(), "a [b] c");
    let scene = run.scene.as_ref().unwrap();
    let source = scene.sources.iter().find(|s| s.track.id == "b").unwrap();
    assert_eq!(source.start_s, 63.0);
    assert_eq!(run.aside(), ["x 40"], "the other waits in its place");

    // Taken up and left at once: it was begun before, so it is not lost.
    run.put_on(&songs(&["m"]), 0, 0.0);
    assert_eq!(run.aside(), ["b 63", "x 40"]);
}

#[test]
fn only_what_the_person_began_is_laid_aside() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let id = run.id_of("a");
    run.step(Input::Position { id, seconds: 90.0 });
    run.put_on(&songs(&["x"]), 0, 5.0);
    assert!(run.aside().is_empty(), "a mode's queue");

    run.put_on(&songs(&["y"]), 0, 50.0);
    assert!(run.aside().is_empty(), "only looked into");

    // A mode takes its place: the person's queue waits all the same.
    run.list(&["a", "b"]);
    assert_eq!(run.aside(), ["y 50"]);
}

#[test]
fn a_queue_under_a_scene_is_laid_aside_where_it_waits() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 63.0);
    run.step(Input::Scene {
        parts: vec![voice("v", 1.0)],
        fade_s: 0.0,
    });
    run.local("v");
    run.list(&["x"]);
    assert_eq!(run.aside(), ["a 63"]);
}

#[test]
fn a_queue_played_to_its_end_is_not_begun() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 200.0);
    run.picked("b", Transition::Gapless);
    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id: id.clone() });
    assert_eq!(run.order(), "a [b]");
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    run.engine(EngineEvent::Ended { id });
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert!(run.aside().is_empty(), "{:?}", run.aside());
}

#[test]
fn the_same_songs_put_on_again_leave_no_old_place() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    run.put_on(&songs(&["a", "b"]), 0, 0.0);
    assert_eq!(run.aside(), ["x 40"]);

    run.step(Input::Position {
        id: run.id_of("a"),
        seconds: 90.0,
    });
    run.put_on(&songs(&["a", "b"]), 1, 0.0);
    assert_eq!(run.aside(), ["x 40"], "begun anew from another song");
}

#[test]
fn the_oldest_goes_and_one_can_be_dropped() {
    let mut run = Run::new();
    for id in ["a", "b", "c", "d", "e", "f", "g"] {
        run.put_on(&songs(&[id]), 0, 40.0);
    }
    assert_eq!(run.aside(), ["f 40", "e 40", "d 40", "c 40", "b 40"]);

    let id = run.core.begun()[1].id;
    run.step(Input::Forget(id));
    assert_eq!(run.aside(), ["f 40", "d 40", "c 40", "b 40"]);

    // With the list full, taking up the oldest must not lose it.
    run.put_on(&songs(&["h"]), 0, 40.0);
    let oldest = run.core.begun()[4].id;
    run.step(Input::TakeUp(oldest));
    assert_eq!(run.order(), "[b]");
    assert_eq!(run.aside(), ["h 40", "g 40", "f 40", "d 40", "c 40"]);
}

#[test]
fn a_queue_is_called_what_it_was_put_on_as() {
    let mut run = Run::new();
    let whole = album("one", &["a", "b"]);
    run.put_on(&whole, 1, 40.0);
    run.put_on(&songs(&["r"]), 0, 40.0);
    run.put_on(&songs(&["x", "y"]), 0, 40.0);
    let begun = run.core.begun();
    assert_eq!(begun[0].what(), What::Radio(&song("r")));
    assert_eq!(begun[1].what(), What::Album(&whole[0]));

    // Past its end the radio plays on: the album's name would mislead.
    run.put_on(&whole, 1, 40.0);
    assert_eq!(run.core.begun()[0].what(), What::Songs(2));
    run.picked("alike", Transition::Gapless);
    let id = run.id_of("alike");
    run.engine(EngineEvent::Started { id });
    run.put_on(&songs(&["z"]), 0, 0.0);
    assert_eq!(run.core.begun()[0].what(), What::Radio(&whole[1]));
}

#[test]
fn those_of_the_last_run_come_back_in_their_order() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 40.0);
    run.put_on(&songs(&["b"]), 0, 50.0);
    run.put_on(&songs(&["c"]), 0, 60.0);
    let begun = run.core.begun();
    let kept = begun.iter().map(|one| one.kept().clone());

    let mut next = Run::new();
    next.step(Input::LayAside(kept.collect()));
    assert_eq!(next.aside(), ["b 50", "a 40"]);
}

#[test]
fn a_queue_taken_up_ends_the_pause() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 40.0);
    run.step(Input::List {
        songs: songs(&["x"]),
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    run.step(Input::Paused);
    let id = run.core.begun()[0].id;
    let effects = run.step(Input::TakeUp(id));
    let resumed = effects
        .iter()
        .any(|effect| matches!(effect, Effect::Resume));
    assert!(resumed, "{effects:?}");
}

fn played(effects: &[Effect]) -> usize {
    let played = |effect: &&Effect| matches!(effect, Effect::Scrobble(_, Scrobble::Played));
    effects.iter().filter(played).count()
}

#[test]
fn a_song_taken_up_is_not_counted_again() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    // Laid aside while it still sounds: it counts once the new song cuts it off.
    let cut = run.local("x");
    assert_eq!(played(&cut), 1);

    let again = run.core.begun()[0].id;
    run.step(Input::TakeUp(again));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 162.0,
    });
    let cut = run.step(Input::Stop);
    assert_eq!(played(&cut), 0);
}

#[test]
fn a_song_taken_up_before_the_other_came_counts_once() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    let a = run.core.begun()[0].id;
    let mut count = played(&run.step(Input::TakeUp(a)));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 162.0,
    });
    count += played(&run.step(Input::Stop));
    assert_eq!(count, 1);
}

#[test]
fn the_rest_a_mode_replaces_is_laid_aside() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b", "c"]), 0, 100.0);
    run.step(Input::Choose(songs(&["m", "n"])));
    assert_eq!(run.order(), "[a] m n");
    assert_eq!(run.aside(), ["a 100"]);

    run.put_on(&songs(&["x"]), 0, 0.0);
    assert_eq!(run.aside(), ["a 100"], "the mode's list");
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    assert_eq!(run.order(), "[a] b c");
}

/// The run closed and begun again.
fn restarted(mut run: Run) -> Run {
    run.step(Input::Stop);
    let mut next = Run::new();
    next.step(Input::Restore(run.core.kept()));
    next
}

#[test]
fn a_restart_does_not_make_a_queue_begun() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 5.0);
    let mut run = restarted(run);
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert!(run.aside().is_empty(), "only looked into");

    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 200.0);
    run.picked("b", Transition::Gapless);
    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id: id.clone() });
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    run.engine(EngineEvent::Ended { id });
    let mut run = restarted(run);
    assert_eq!(run.order(), "a [b]");
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert!(run.aside().is_empty(), "played to its end");
}

#[test]
fn one_without_its_song_is_left_out() {
    let mut run = Run::new();
    let lost = |at| Kept {
        at,
        songs: songs(&["a"]),
        ..Kept::default()
    };
    run.step(Input::LayAside(vec![lost(None), lost(Some(4))]));
    assert!(run.core.begun().is_empty());
}

#[test]
fn a_stop_while_the_song_loads_keeps_its_place() {
    let mut run = Run::new();
    let mut kept = Kept {
        at: Some(0),
        position_s: 160.0,
        songs: songs(&["a"]),
        ..Kept::default()
    };
    run.step(Input::LayAside(vec![kept.clone()]));
    run.put_on(&songs(&["x"]), 0, 40.0);
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    run.step(Input::Stop);
    assert_eq!(run.core.queue().waits(), Some(160.0));

    // What ends while it loads says nothing of it: counted before, it stays so.
    let mut run = Run::new();
    kept.counted = true;
    run.step(Input::LayAside(vec![kept]));
    run.put_on(&songs(&["x"]), 0, 190.0);
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    let x = run.id_of("x");
    run.engine(EngineEvent::Ended { id: x });
    run.hear("a", 162.0);
    assert_eq!(played(&run.step(Input::Stop)), 0);
}

#[test]
fn songs_that_could_not_be_loaded_still_wait() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b", "c"]), 0, 200.0);
    for id in ["b", "c"] {
        let ask = *run.asks.last().unwrap();
        run.step(Input::PickFailed {
            ask,
            song: song(id),
            why: "gone".into(),
        });
    }
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert_eq!(run.aside(), ["b 0"]);
}

#[test]
fn a_mode_replacing_the_rest_early_loses_nothing() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b", "c"]), 0, 22.0);
    run.step(Input::Choose(songs(&["m", "n"])));
    assert_eq!(run.aside(), ["a 22"]);
}

#[test]
fn a_song_counted_before_a_restart_is_not_counted_again() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    assert_eq!(played(&run.step(Input::Stop)), 1);
    let mut run = restarted(run);
    run.put_on(&songs(&["x"]), 0, 0.0);
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    run.hear("a", 162.0);
    assert_eq!(played(&run.step(Input::Stop)), 0);
}

#[test]
fn songs_never_heard_do_not_push_out_what_was() {
    let mut run = Run::new();
    run.put_on(&songs(&["real"]), 0, 60.0);
    run.step(Input::Stop);
    for id in ["a", "b", "c", "d", "e", "f"] {
        let next = format!("{id}2");
        run.step(Input::PutOn {
            songs: songs(&[id, &next]),
            at: 0,
            guests: Guests::Never,
        });
        run.step(Input::FetchFailed {
            piece: Piece::Song(song(id)),
            why: "gone".into(),
        });
        let ask = *run.asks.last().unwrap();
        run.step(Input::PickFailed {
            ask,
            song: song(&next),
            why: "gone".into(),
        });
        let ask = *run.asks.last().unwrap();
        run.step(Input::NothingMore { ask });
    }
    assert_eq!(run.aside(), ["real 60"]);

    // Stopped before its first song was there, it waits at that one, not the next.
    let mut run = Run::new();
    run.step(Input::PutOn {
        songs: songs(&["a", "b"]),
        at: 0,
        guests: Guests::Never,
    });
    let mut run = restarted(run);
    assert_eq!(run.order(), "[a] b");
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert!(run.aside().is_empty(), "{:?}", run.aside());
}

#[test]
fn an_ended_queue_stays_ended_over_two_restarts() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 200.0);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let id = run.id_of("a");
    run.engine(EngineEvent::Ended { id });
    let run = restarted(restarted(run));
    assert_eq!(run.core.queue().waits(), None);
}

#[test]
fn a_song_taken_up_stays_counted_over_a_stop() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    run.put_on(&songs(&["x"]), 0, 160.0);
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    run.hear("a", 162.0);
    assert_eq!(played(&run.step(Input::Stop)), 0);
    run.step(Input::Resumed);
    run.hear("a", 200.0);
    assert_eq!(played(&run.step(Input::Stop)), 0);
}

/// The song the scene plays, and the second it begins at.
fn plays(run: &Run) -> (String, f64) {
    let scene = run.scene.as_ref().expect("a scene");
    let source = scene.sources.first().expect("a song");
    (source.track.id.clone(), source.start_s)
}

fn undoable(run: &Run) -> bool {
    run.core.undoable(run.now).is_some()
}

#[test]
fn an_undo_brings_back_the_song_and_second() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b", "c"]), 1, 63.0);
    run.put_on(&songs(&["x", "y"]), 0, 40.0);
    assert!(undoable(&run));

    run.step(Input::Undo);
    assert_eq!(plays(&run), ("b".to_string(), 63.0));
    let ids: Vec<_> = run
        .core
        .queue()
        .entries()
        .iter()
        .map(|e| e.song.id.clone())
        .collect();
    assert_eq!(ids, ["a", "b", "c"], "the new queue is dropped");
    assert!(run.aside().is_empty(), "the new queue is not laid aside");
    assert!(!undoable(&run), "once");
}

#[test]
fn a_queue_only_looked_into_can_be_undone() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 5.0);
    run.put_on(&songs(&["x"]), 0, 0.0);
    assert!(run.aside().is_empty());

    run.step(Input::Undo);
    assert_eq!(plays(&run), ("a".to_string(), 5.0));
}

#[test]
fn an_undo_leaves_no_copy_under_begun() {
    let mut run = Run::new();
    run.put_on(&songs(&["a", "b"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    assert_eq!(run.aside(), ["a 63"]);

    run.step(Input::Undo);
    assert!(run.aside().is_empty());
}

#[test]
fn an_undo_after_its_time_does_nothing() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    run.now += Duration::from_secs(31);
    assert!(!undoable(&run));

    run.step(Input::Undo);
    assert_eq!(plays(&run).0, "x");
}

#[test]
fn a_later_put_on_or_take_up_or_scene_ends_the_undo() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    run.put_on(&songs(&["y"]), 0, 40.0);
    run.step(Input::Undo);
    assert_eq!(plays(&run).0, "x", "the undo is of the last put on only");

    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    let id = run.core.begun()[0].id;
    run.step(Input::TakeUp(id));
    assert!(!undoable(&run));

    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    run.step(Input::Scene {
        parts: Vec::new(),
        fade_s: 0.0,
    });
    assert!(!undoable(&run));
}

#[test]
fn nothing_replaced_is_nothing_to_undo() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 63.0);
    assert!(!undoable(&run));
}

#[test]
fn the_undo_names_what_comes_back() {
    let mut run = Run::new();
    run.put_on(&album("al", &["a", "b"]), 0, 63.0);
    run.put_on(&songs(&["x"]), 0, 40.0);
    let undo = run.core.undoable(run.now).expect("undoable");
    assert!(matches!(undo.what(), What::Album(_)));
}

#[test]
fn a_song_undone_after_it_was_cut_is_not_counted_again() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    let cut = run.local("x");
    let mut count = played(&cut);
    count += played(&run.step(Input::Undo));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 162.0,
    });
    count += played(&run.step(Input::Stop));
    assert_eq!(count, 1, "a counted once, at the cut");
}

#[test]
fn a_song_undone_before_the_other_came_counts_once() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 160.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    let mut count = played(&run.step(Input::Undo));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 162.0,
    });
    count += played(&run.step(Input::Stop));
    assert_eq!(count, 1, "a counted once");
}

#[test]
fn a_song_heard_on_past_its_count_and_undone_counts_once() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 60.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 160.0,
    });
    let mut count = played(&run.step(Input::Undo));
    assert_eq!(plays(&run), ("a".into(), 160.0));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 165.0,
    });
    count += played(&run.step(Input::Stop));
    assert_eq!(count, 1, "a counted once");
}

#[test]
fn a_song_heard_on_past_its_count_and_taken_up_counts_once() {
    let mut run = Run::new();
    run.put_on(&songs(&["a"]), 0, 60.0);
    run.step(Input::PutOn {
        songs: songs(&["x"]),
        at: 0,
        guests: Guests::Never,
    });
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 160.0,
    });
    let again = run.core.begun()[0].id;
    let mut count = played(&run.step(Input::TakeUp(again)));
    // It goes on where it sounded, not back where x was put on.
    assert_eq!(plays(&run), ("a".into(), 160.0));
    let a = run.id_of("a");
    run.step(Input::Position {
        id: a,
        seconds: 165.0,
    });
    count += played(&run.step(Input::Stop));
    assert_eq!(count, 1, "a counted once");
}
