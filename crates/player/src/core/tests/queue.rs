//! The queue: what plays next, jumping and going back, and changes under a picked song.

use klang_engine::Event as EngineEvent;

use super::{Run, emitted, fetched, path, song};
use crate::core::Piece;
use crate::core::{Edit, Effect, Input, Pause, Queue, Spot};
use crate::mixer::{Made, Transition};
use crate::{Event, Song, Start};

fn songs(ids: &[&str]) -> Vec<Song> {
    ids.iter().map(|id| song(id)).collect()
}

impl Run {
    /// The list plays from its first song, what follows it is asked for.
    pub(super) fn list(&mut self, ids: &[&str]) {
        self.step(Input::List {
            songs: songs(ids),
            at: 0,
            how: Start::Cut,
            pause: Pause::Keep,
        });
        self.arrive(ids[0]);
    }

    /// The song's file comes and it begins.
    pub(super) fn arrive(&mut self, id: &str) -> Vec<Effect> {
        self.local(id);
        let id = self.id_of(id);
        self.engine(EngineEvent::Started { id })
    }

    /// The queue as ids, the one playing in brackets, a broken one with a "!".
    pub(super) fn order(&self) -> String {
        let queue = self.core.queue();
        let names = queue.entries().iter().map(|entry| {
            let broken = if entry.broken { "!" } else { "" };
            match queue.playing() == Some(entry.key) {
                true => format!("[{}{broken}]", entry.song.id),
                false => format!("{}{broken}", entry.song.id),
            }
        });
        names.collect::<Vec<_>>().join(" ")
    }

    /// Key of the first entry with this song.
    pub(super) fn key(&self, id: &str) -> u32 {
        let queue = self.core.queue();
        let entry = queue.entries().iter().find(|entry| entry.song.id == id);
        entry.expect("the song is in the queue").key
    }

    pub(super) fn edit(&mut self, edit: Edit) -> Vec<Effect> {
        self.step(Input::Edit(edit))
    }

    pub(super) fn pick_fails(&mut self, id: &str) -> Vec<Effect> {
        let ask = *self.asks.last().unwrap();
        self.step(Input::PickFailed {
            ask,
            song: song(id),
            why: "gone".into(),
        })
    }
}

/// What the last ask in `effects` wants: an entry's song, "?" for the chooser's.
fn asked(effects: &[Effect]) -> Option<&str> {
    effects.iter().rev().find_map(|effect| match effect {
        Effect::Ask { queued, .. } => Some(queued.as_ref().map_or("?", |song| &song.id)),
        _ => None,
    })
}

fn resumes(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::Resume))
}

#[test]
fn the_queue_goes_on_by_itself_then_the_chooser_picks_and_joins() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    assert_eq!(run.order(), "[a] b");

    run.picked("b", Transition::Gapless);
    assert_eq!(run.order(), "[a] b", "b is marked before it plays");
    let b = run.id_of("b");
    let effects = run.engine(EngineEvent::Started { id: b });
    assert_eq!(run.order(), "a [b]");
    assert_eq!(asked(&effects), Some("?"));

    run.picked("r", Transition::Gapless);
    let r = run.id_of("r");
    run.engine(EngineEvent::Started { id: r });
    assert_eq!(run.order(), "a b [r]");
}

#[test]
fn a_list_can_start_in_its_middle() {
    let mut run = Run::new();
    let effects = run.step(Input::List {
        songs: songs(&["a", "b", "c"]),
        at: 1,
        how: Start::Cut,
        pause: Pause::End,
    });
    assert_eq!(fetched(&effects), ["b"]);
    assert_eq!(run.order(), "a [b] c");
    assert_eq!(asked(&run.arrive("b")), Some("c"));
}

#[test]
fn a_song_added_next_takes_the_place_of_the_picked_one() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.picked("b", Transition::Crossfade(4.0));
    assert_eq!(run.ids().len(), 2);

    let effects = run.edit(Edit::Add {
        songs: songs(&["x"]),
        spot: Spot::Next,
    });
    assert_eq!(run.order(), "[a] x b");
    assert_eq!(asked(&effects), Some("x"));
    assert_eq!(run.ids().len(), 1, "b still waits after a");
    let a = &run.scene.as_ref().unwrap().sources[0];
    assert!(a.ramps.is_empty(), "a still leads out into b");
}

#[test]
fn a_change_further_back_leaves_the_picked_song() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    run.picked("b", Transition::Gapless);

    let effects = run.edit(Edit::Add {
        songs: songs(&["x"]),
        spot: Spot::End,
    });
    let c = run.key("c");
    let more = run.edit(Edit::Remove { key: c });

    assert_eq!(run.order(), "[a] b x");
    assert!(asked(&effects).is_none() && asked(&more).is_none());
    assert_eq!(run.ids().len(), 2);
}

#[test]
fn songs_added_after_the_chooser_ran_dry_follow() {
    let mut run = Run::new();
    run.list(&["a"]);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });

    let effects = run.edit(Edit::Add {
        songs: songs(&["b"]),
        spot: Spot::End,
    });
    assert_eq!(asked(&effects), Some("b"));
}

#[test]
fn adding_to_a_silent_queue_plays_nothing() {
    let mut run = Run::new();
    let effects = run.edit(Edit::Add {
        songs: songs(&["a", "b"]),
        spot: Spot::End,
    });
    assert!(effects.is_empty(), "{effects:?}");

    let effects = run.step(Input::Skip);
    assert_eq!(fetched(&effects), ["a"]);
    assert_eq!(run.order(), "[a] b");
}

#[test]
fn moving_removing_and_clearing_spare_what_plays() {
    let mut run = Run::new();
    run.list(&["a", "b", "c", "d"]);
    let (a, b, d) = (run.key("a"), run.key("b"), run.key("d"));

    run.edit(Edit::Move {
        key: d,
        before: Some(b),
    });
    assert_eq!(run.order(), "[a] d b c");
    run.edit(Edit::Move {
        key: d,
        before: None,
    });
    assert_eq!(run.order(), "[a] b c d");
    run.edit(Edit::Move {
        key: b,
        before: Some(b),
    });
    run.edit(Edit::Move {
        key: b,
        before: Some(99),
    });
    run.edit(Edit::Remove { key: a });
    assert_eq!(run.order(), "[a] b c d");
    run.edit(Edit::Clear);
    assert_eq!(run.order(), "[a]");
}

#[test]
fn skips_pressed_fast_go_one_further_each() {
    let mut run = Run::new();
    run.list(&["a", "b", "c", "d"]);
    run.step(Input::Skip);
    run.step(Input::Skip);
    run.step(Input::Skip);
    assert_eq!(run.order(), "a b c [d]");
    run.local("b");
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "a");
    run.local("d");
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "d");
}

#[test]
fn back_goes_to_the_song_before_or_to_the_start() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.picked("b", Transition::Gapless);
    run.step(Input::Skip);
    let id = run.id_of("b");
    run.engine(EngineEvent::Started { id });

    let effects = run.step(Input::Back { position_s: 30.0 });
    assert!(matches!(effects[..], [Effect::Seek(0.0)]), "{effects:?}");
    run.step(Input::Back { position_s: 1.0 });
    assert_eq!(run.order(), "[a] b");

    // Nothing before a: it starts anew.
    run.arrive("a");
    let effects = run.step(Input::Back { position_s: 1.0 });
    assert!(matches!(effects[..], [Effect::Seek(0.0)]), "{effects:?}");
}

#[test]
fn back_pressed_twice_while_loading_goes_two_back() {
    // The old song's position says nothing about the one on its way.
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    let c = run.key("c");
    run.step(Input::Jump(c));
    run.arrive("c");

    run.step(Input::Back { position_s: 1.0 });
    run.step(Input::Back { position_s: 60.0 });
    assert_eq!(run.order(), "[a] b c");
}

#[test]
fn a_jump_ends_the_pause_once_its_song_is_there() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let b = run.key("b");

    let effects = run.step(Input::Jump(b));
    assert!(!resumes(&effects), "a would sound again until b is there");
    assert!(resumes(&run.local("b")));

    // Paused again while on its way: it stays paused.
    let a = run.key("a");
    run.step(Input::Jump(a));
    run.step(Input::Paused);
    run.core.fetches = Default::default();
    assert!(!resumes(&run.local("a")));
}

#[test]
fn an_entry_that_cannot_be_fetched_is_passed_over() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);

    let effects = run.pick_fails("b");
    assert!(matches!(emitted(&effects)[0], Event::Failed { song, .. } if song.id == "b"));
    assert_eq!(asked(&effects), Some("c"));
    assert_eq!(run.order(), "[a] b! c");

    // Asked for by hand it gets another chance.
    let b = run.key("b");
    run.step(Input::Jump(b));
    assert_eq!(run.order(), "a [b] c");
}

#[test]
fn a_server_gone_for_a_while_does_not_spoil_the_whole_queue() {
    let mut run = Run::new();
    run.list(&["a", "b", "c", "d", "e", "f", "g", "h", "i"]);
    for id in ["b", "c", "d"] {
        run.pick_fails(id);
    }
    let effects = run.pick_fails("e");
    assert!(asked(&effects).is_none(), "asked on and on");

    // a ends: the rest gets another try.
    let a = run.id_of("a");
    let effects = run.engine(EngineEvent::Ended { id: a });
    assert_eq!(asked(&effects), Some("f"));
    run.picked("f", Transition::Gapless);
    assert_eq!(run.order(), "a b! c! d! e! [f] g h i");
}

#[test]
fn the_old_song_failing_does_not_mark_the_one_on_its_way() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let a = run.id_of("a");
    let why = || "bad".to_string();
    run.engine(EngineEvent::Failed { id: a, why: why() });
    run.local("a");
    let again = run.id_of("a");
    run.now += std::time::Duration::from_secs(1);

    let b = run.key("b");
    run.step(Input::Jump(b));
    run.engine(EngineEvent::Failed {
        id: again,
        why: why(),
    });
    assert_eq!(run.order(), "a [b]");
    run.local("b");
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "b");
}

#[test]
fn the_same_song_twice_in_a_row_plays_twice() {
    let mut run = Run::new();
    run.list(&["a", "a", "b"]);
    let effects = run.picked("a", Transition::Gapless);
    assert_eq!(emitted(&effects), [&Event::Next(song("a"), Made::Here)]);
    let second = run.ids()[1].clone();
    let effects = run.engine(EngineEvent::Started { id: second });
    assert_eq!(run.order(), "a [a] b");
    assert_eq!(asked(&effects), Some("b"));
}

#[test]
fn new_songs_to_follow_keep_what_was_played() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    run.picked("b", Transition::Gapless);
    run.step(Input::Skip);

    let effects = run.step(Input::Choose(songs(&["x", "y"])));
    assert_eq!(run.order(), "a [b] x y");
    assert_eq!(asked(&effects), Some("x"));
}

#[test]
fn a_late_answer_for_a_removed_song_is_not_taken() {
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    let late = *run.asks.last().unwrap();
    let b = run.key("b");
    run.edit(Edit::Remove { key: b });

    run.step(Input::Picked {
        ask: late,
        song: song("b"),
        path: path("b"),
        transition: Transition::Gapless,
        made: Made::Here,
    });
    assert_eq!(run.ids().len(), 1, "b follows though it was removed");
    run.picked("c", Transition::Gapless);
    assert_eq!(run.ids().len(), 2);
}

#[test]
fn a_skip_into_nothing_does_not_end_a_later_pause() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.step(Input::Skip);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });

    // Later a mode hands over songs while the music is paused: they wait in the pause.
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a });
    run.step(Input::Stop);
    run.step(Input::Choose(songs(&["b"])));
    assert!(!resumes(&run.picked("b", Transition::Gapless)));

    run.step(Input::Skip);
    run.step(Input::Scene {
        parts: Vec::new(),
        fade_s: 0.0,
    });
    run.step(Input::Choose(songs(&["c"])));
    assert!(!resumes(&run.picked("c", Transition::Gapless)));
}

#[test]
fn a_jump_to_a_song_broken_when_fresh_tries_it_again() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    // Its file fails, the fresh one from the server too.
    for _ in 0..2 {
        run.now += std::time::Duration::from_secs(1);
        run.arrive("b");
        let id = run.id_of("b");
        let why = "bad".to_string();
        run.engine(EngineEvent::Failed { id, why });
    }
    assert_eq!(run.order(), "a [b!]");

    let effects = run.step(Input::Jump(b));
    assert_eq!(fetched(&effects), ["b"]);
}

#[test]
fn a_failed_jump_leaves_the_mark_on_the_song_playing() {
    let mut run = Run::new();
    run.list(&["a", "b", "c", "d"]);
    let (a, c) = (run.key("a"), run.key("c"));
    run.step(Input::Jump(c));
    let effects = run.step(Input::FetchFailed {
        piece: Piece::Song(song("c")),
        why: "gone".into(),
    });
    assert_eq!(run.order(), "[a] b c! d");
    assert_eq!(asked(&effects), Some("b"));
    run.edit(Edit::Remove { key: a });
    assert_eq!(run.order(), "[a] b c! d");
}

#[test]
fn a_server_gone_to_the_end_of_the_queue_is_asked_again_when_the_song_ends() {
    let mut run = Run::new();
    run.list(&["a", "b", "c", "d", "e"]);
    for id in ["b", "c", "d", "e"] {
        run.pick_fails(id);
    }
    let a = run.id_of("a");
    let effects = run.engine(EngineEvent::Ended { id: a });
    assert_eq!(asked(&effects), Some("?"));

    // Still gone: a few tries, then it ends and says so.
    let mut last = Vec::new();
    for _ in 0..=super::super::PICK_TRIES {
        last = run.pick_fails("r");
    }
    assert!(emitted(&last).contains(&&Event::Idle), "{last:?}");
}

#[test]
fn the_new_song_is_in_place_before_the_pause_ends() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    let effects = run.local("b");
    let at = |wanted: fn(&Effect) -> bool| effects.iter().position(wanted).unwrap();
    assert!(at(|e| matches!(e, Effect::Scene(_))) < at(|e| matches!(e, Effect::Resume)));
}

#[test]
fn a_skip_past_the_end_keeps_the_jump_on_its_way() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.step(Input::Skip);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    assert!(resumes(&run.local("b")), "b waits in the pause");
}

#[test]
fn songs_to_follow_play_after_the_music_ended() {
    let mut run = Run::new();
    run.list(&["a"]);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let a = run.id_of("a");
    run.engine(EngineEvent::Ended { id: a });
    run.engine(EngineEvent::Idle);

    run.step(Input::Choose(songs(&["b"])));
    run.picked("b", Transition::Gapless);
    assert_eq!(run.scene.as_ref().unwrap().sources[0].track.id, "b");
}

#[test]
fn after_a_failed_jump_the_next_entry_follows_whatever_was_picked() {
    let fails = |run: &mut Run| {
        run.step(Input::FetchFailed {
            piece: Piece::Song(song("c")),
            why: "gone".into(),
        })
    };

    // A skip past the jump had found that nothing follows.
    let mut run = Run::new();
    run.list(&["a", "b", "c"]);
    let c = run.key("c");
    run.step(Input::Jump(c));
    run.step(Input::Skip);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    let effects = fails(&mut run);
    assert_eq!(run.order(), "[a] b c!");
    assert_eq!(asked(&effects), Some("b"));

    // The song after the jump was picked already.
    let mut run = Run::new();
    run.step(Input::List {
        songs: songs(&["a", "b", "c", "d"]),
        at: 0,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    run.local("a");
    let c = run.key("c");
    run.step(Input::Jump(c));
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    run.picked("d", Transition::Gapless);
    let effects = fails(&mut run);
    assert_eq!(run.order(), "[a] b c! d");
    assert_eq!(asked(&effects), Some("b"));
}

#[test]
fn a_skip_into_nothing_over_a_loading_scene_is_forgotten_too() {
    let mut run = Run::new();
    run.step(Input::Scene {
        parts: vec![super::voice("x", 1.0)],
        fade_s: 0.0,
    });
    run.step(Input::Skip);
    let ask = *run.asks.last().unwrap();
    run.step(Input::NothingMore { ask });
    run.step(Input::Choose(songs(&["c"])));
    assert!(!resumes(&run.picked("c", Transition::Gapless)));
}

/// Ids of the entries that carry the "next" mark.
fn marked(queue: &Queue) -> Vec<&str> {
    let entries = queue.entries().iter().filter(|entry| entry.next);
    entries.map(|entry| entry.song.id.as_str()).collect()
}

fn ids(queue: &Queue) -> Vec<&str> {
    queue.entries().iter().map(|e| e.song.id.as_str()).collect()
}

/// A queue of a, b, c at its first song.
fn abc() -> Queue {
    let mut queue = Queue::default();
    queue.replace(songs(&["a", "b", "c"]));
    queue.go(1);
    queue
}

fn next(queue: &mut Queue, id: &str) {
    queue.edit(Edit::Add {
        songs: songs(&[id]),
        spot: Spot::Next,
    });
}

#[test]
fn songs_added_next_keep_the_order_they_came_in() {
    let mut queue = abc();
    next(&mut queue, "x");
    next(&mut queue, "y");
    assert_eq!(ids(&queue), ["a", "x", "y", "b", "c"]);
    assert_eq!(marked(&queue), ["x", "y"]);

    queue.edit(Edit::Add {
        songs: songs(&["z"]),
        spot: Spot::End,
    });
    assert_eq!(marked(&queue), ["x", "y"]);
}

#[test]
fn a_mark_goes_once_the_song_has_played() {
    let mut queue = abc();
    next(&mut queue, "x");
    next(&mut queue, "y");
    queue.go(queue.entries()[1].key);
    assert_eq!(
        marked(&queue),
        ["y"],
        "x plays now, so it is no longer waiting"
    );

    queue.go(queue.entries()[3].key);
    assert!(marked(&queue).is_empty());
}

#[test]
fn a_moved_song_keeps_its_mark_only_inside_the_block() {
    let mut queue = abc();
    next(&mut queue, "x");
    next(&mut queue, "y");
    let (x, y, c) = (
        queue.entries()[1].key,
        queue.entries()[2].key,
        queue.entries()[4].key,
    );

    queue.edit(Edit::Move {
        key: y,
        before: Some(x),
    });
    assert_eq!(ids(&queue), ["a", "y", "x", "b", "c"]);
    assert_eq!(marked(&queue), ["y", "x"]);

    queue.edit(Edit::Move {
        key: y,
        before: None,
    });
    assert_eq!(ids(&queue), ["a", "x", "b", "c", "y"]);
    assert_eq!(marked(&queue), ["x"]);

    queue.edit(Edit::Move {
        key: c,
        before: Some(x),
    });
    assert_eq!(ids(&queue), ["a", "c", "x", "b", "y"]);
    assert_eq!(marked(&queue), ["x"], "c in front: x still waits as added");
}

#[test]
fn a_put_on_list_carries_no_marks() {
    let mut queue = abc();
    next(&mut queue, "x");
    queue.replace(songs(&["p", "q"]));
    assert!(marked(&queue).is_empty());
}

#[test]
fn marks_are_kept_over_a_restart() {
    let mut queue = abc();
    next(&mut queue, "x");
    next(&mut queue, "y");
    let kept = queue.kept(0.0);
    assert_eq!(kept.next, [1, 2]);

    let mut back = Queue::default();
    back.restore(kept);
    assert_eq!(marked(&back), ["x", "y"]);
}

#[test]
fn going_back_keeps_the_marks_of_songs_not_yet_played() {
    let mut queue = abc();
    queue.go(queue.entries()[1].key);
    next(&mut queue, "x");
    next(&mut queue, "y");
    assert_eq!(ids(&queue), ["a", "b", "x", "y", "c"]);

    // Back to a: b comes again, then x and y, still waiting as added.
    queue.go(queue.entries()[0].key);
    assert_eq!(marked(&queue), ["x", "y"]);

    // A new song added next joins them, behind y.
    next(&mut queue, "w");
    assert_eq!(ids(&queue), ["a", "b", "x", "y", "w", "c"]);
    assert_eq!(marked(&queue), ["x", "y", "w"]);
}

#[test]
fn a_marked_song_moved_away_from_the_block_loses_its_mark() {
    let mut queue = abc();
    next(&mut queue, "x");
    next(&mut queue, "y");
    let (x, y, b) = (
        queue.entries()[1].key,
        queue.entries()[2].key,
        queue.entries()[3].key,
    );
    queue.edit(Edit::Move {
        key: b,
        before: Some(x),
    });
    assert_eq!(ids(&queue), ["a", "b", "x", "y", "c"]);

    // y goes in front of b, away from x: x still waits as added, y is moved out.
    queue.edit(Edit::Move {
        key: y,
        before: Some(b),
    });
    assert_eq!(ids(&queue), ["a", "y", "b", "x", "c"]);
    assert_eq!(marked(&queue), ["x"]);
}
