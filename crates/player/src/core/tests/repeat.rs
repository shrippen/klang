//! Shuffling the queue and repeating a song or the queue.

use klang_engine::Event as EngineEvent;

use super::{Run, song};
use crate::core::{Edit, Effect, Input, Repeat, Sleep, Spot};
use crate::mixer::Transition;

const IDS: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];

fn asked(effects: &[Effect]) -> Option<&str> {
    effects.iter().rev().find_map(|effect| match effect {
        Effect::Ask { queued, .. } => Some(queued.as_ref().map_or("?", |song| &song.id)),
        _ => None,
    })
}

fn sorted(order: &str) -> Vec<String> {
    let mut words: Vec<String> = order
        .replace(['[', ']'], "")
        .split(' ')
        .map(String::from)
        .collect();
    words.sort();
    words
}

impl Run {
    fn repeat(&mut self, repeat: Repeat) -> Vec<Effect> {
        self.edit(Edit::Repeat(repeat))
    }

    fn ends(&mut self, track: &str) -> Vec<Effect> {
        let id = self.id_of(track);
        self.engine(EngineEvent::Ended { id })
    }
}

#[test]
fn a_shuffle_keeps_the_song_playing_and_the_next_block_and_all_songs() {
    let mut run = Run::new();
    run.list(&IDS);
    run.edit(Edit::Add {
        songs: vec![song("x"), song("y")],
        spot: Spot::Next,
    });
    let before = run.order();
    assert_eq!(before, "[a] x y b c d e f g h i j");

    run.edit(Edit::Shuffle { seed: 7 });
    let after = run.order();
    assert!(after.starts_with("[a] x y "), "{after}");
    assert_ne!(after, before);
    assert_eq!(sorted(&after), sorted(&before));

    // The same seed, the same order; the queue is not shuffled twice into the same.
    let mut again = Run::new();
    again.list(&IDS);
    again.edit(Edit::Add {
        songs: vec![song("x"), song("y")],
        spot: Spot::Next,
    });
    again.edit(Edit::Shuffle { seed: 7 });
    assert_eq!(again.order(), after);
    again.edit(Edit::Shuffle { seed: 8 });
    assert_ne!(again.order(), after);
}

#[test]
fn a_shuffle_that_changes_the_next_song_takes_the_picked_one_out_of_the_scene() {
    let mut run = Run::new();
    run.list(&IDS);
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids().len(), 2);

    let effects = run.edit(Edit::Shuffle { seed: 7 });
    let order = run.order();
    assert!(!order.starts_with("[a] b "), "{order}");
    assert_eq!(run.ids(), [run.id_of("a")]);
    let next = order.split(' ').nth(1).unwrap();
    assert_eq!(asked(&effects), Some(next));
}

#[test]
fn a_skip_with_repeat_one_goes_on_to_the_next_song() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.step(Input::Skip);
    assert_eq!(run.order(), "a [b]");
}

#[test]
fn repeat_off_again_lets_the_next_song_mix_in() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.repeat(Repeat::Off);
    run.picked("b", Transition::Gapless);
    assert_eq!(run.ids().len(), 2);
}

#[test]
fn repeat_all_goes_back_to_the_first_entry_after_the_last() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::All);
    let b = run.key("b");
    run.step(Input::Jump(b));
    let effects = run.arrive("b");

    // The first entry follows the last, not the chooser's song.
    assert_eq!(asked(&effects), Some("a"));
    run.picked("a", Transition::Gapless);
    assert_eq!(run.ids().len(), 2);
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id });
    assert_eq!(run.order(), "[a] b");
}

#[test]
fn repeat_all_asks_for_the_first_entry_when_it_is_set_on_the_last() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let b = run.key("b");
    run.step(Input::Jump(b));
    run.arrive("b");
    let effects = run.repeat(Repeat::All);
    assert_eq!(asked(&effects), Some("a"));
}

#[test]
fn the_sleep_timer_at_the_song_end_wins_over_repeat_one() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.step(Input::Sleep(Sleep::SongEnd));
    let effects = run.ends("a");
    assert!(effects.iter().any(|e| matches!(e, Effect::Pause)));
}

#[test]
fn repeat_is_kept_over_a_restart() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::All);
    let kept = run.core.kept();
    assert_eq!(kept.repeat, Repeat::All);

    let mut next = Run::new();
    next.step(Input::Restore(kept));
    assert_eq!(next.core.queue().repeat(), Repeat::All);
}

#[test]
fn repeat_one_lines_the_song_up_behind_itself_before_it_ends() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let effects = run.repeat(Repeat::One);
    assert_eq!(asked(&effects), Some("a"));
    run.picked("a", Transition::Gapless);
    let ids = run.ids();
    assert_eq!(ids.len(), 2, "a second source of a waits behind it");

    // The second source begins by itself: the queue stays at a.
    run.engine(EngineEvent::Ended { id: ids[0].clone() });
    run.engine(EngineEvent::Started { id: ids[1].clone() });
    assert_eq!(run.order(), "[a] b");
}

#[test]
fn a_skip_goes_by_the_song_lined_up_behind_itself() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.picked("a", Transition::Gapless);
    run.step(Input::Skip);
    assert_eq!(run.order(), "a [b]");
}

#[test]
fn the_sleep_timer_pauses_at_the_end_of_a_song_lined_up_to_repeat() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.picked("a", Transition::Gapless);
    run.step(Input::Sleep(Sleep::SongEnd));
    assert_eq!(run.ids().len(), 1, "it no longer mixes into itself");
    let effects = run.ends("a");
    assert!(effects.iter().any(|e| matches!(e, Effect::Pause)));
}

#[test]
fn repeat_off_takes_the_song_lined_up_behind_itself_away() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    run.repeat(Repeat::One);
    run.picked("a", Transition::Gapless);
    let effects = run.repeat(Repeat::Off);
    assert_eq!(run.ids().len(), 1);
    assert_eq!(asked(&effects), Some("b"));
}

#[test]
fn a_skip_at_the_end_with_repeat_one_asks_the_chooser_and_cuts_nothing_later() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.repeat(Repeat::One);
    run.picked("a", Transition::Gapless);
    let effects = run.step(Input::Skip);
    assert_eq!(asked(&effects), Some("?"), "what follows the queue");
    assert_eq!(run.ids().len(), 1, "the copy is out of the scene");

    // The chooser's song comes and plays; nothing cuts it later.
    run.picked("z", Transition::Gapless);
    assert_eq!(run.order(), "a [z]");
}

#[test]
fn a_failed_copy_ends_the_repeat_without_marking_the_song_playing() {
    let mut run = Run::new();
    run.list(&["a", "b"]);
    let effects = run.repeat(Repeat::One);
    assert_eq!(asked(&effects), Some("a"));
    let effects = run.pick_fails("a");
    assert_eq!(run.order(), "[a] b");
    assert_eq!(run.core.queue().repeat(), Repeat::Off);
    assert_eq!(asked(&effects), Some("b"));
}

#[test]
fn a_song_added_while_a_skip_waits_is_what_the_skip_plays() {
    let mut run = Run::new();
    run.list(&["a"]);
    run.repeat(Repeat::One);
    run.picked("a", Transition::Gapless);
    run.step(Input::Skip);

    // b joins while the chooser is still asked: the skip goes to b, not to a again.
    let effects = run.edit(Edit::Add {
        songs: vec![song("b")],
        spot: Spot::End,
    });
    assert_eq!(asked(&effects), Some("b"));
    run.picked("b", Transition::Gapless);
    assert_eq!(run.order(), "a [b]");
}
