//! The DJ: when a guest is asked for, which one comes, and when none does.

use klang_engine::Event as EngineEvent;
use klang_navidrome::Song;

use super::{Run, song};
use crate::core::{Ask, Edit, Effect, Guest, Guests, Input, Repeat};
use crate::mixer::Transition;
use crate::settings::Dj;

/// The day the runner says it is.
const DAY: i64 = 21_000;

fn iso(day: i64) -> String {
    let (year, month, day) = crate::date::civil_from_days(day);
    format!("{year:04}-{month:02}-{day:02}T10:00:00Z")
}

/// Songs of their own artists, none of an album.
pub(super) fn own(ids: &[&str]) -> Vec<Song> {
    ids.iter().map(|id| known(id, id)).collect()
}

/// A song heard three times, long enough ago to be no "recently played" one.
pub(super) fn known(id: &str, artist: &str) -> Song {
    Song {
        artist: artist.into(),
        play_count: 3,
        played: Some(iso(DAY - 30)),
        ..song(id)
    }
}

/// Never heard.
pub(super) fn fresh(id: &str) -> Song {
    Song {
        play_count: 0,
        played: None,
        ..known(id, id)
    }
}

/// With a heart.
fn loved(id: &str) -> Song {
    Song {
        starred: true,
        ..known(id, id)
    }
}

pub(super) struct Set {
    pub(super) run: Run,
    /// The DJ's asks: (ask, the song it is to be like).
    asked: Vec<(u64, String)>,
    /// What each of them asked the servers.
    pub(super) asks: Vec<Ask>,
}

impl Set {
    pub(super) fn new(level: Dj) -> Set {
        let mut run = Run::new();
        run.core.tuning.dj = level;
        Set {
            run,
            asked: Vec::new(),
            asks: Vec::new(),
        }
    }

    fn note(&mut self, effect: Effect) {
        if let Effect::Company { ask, wish } = effect {
            self.asks.push(wish.ask());
            self.asked.push((ask, wish.like.id));
        }
    }

    pub(super) fn step(&mut self, input: Input) {
        for effect in self.run.step(input) {
            self.note(effect);
        }
    }

    pub(super) fn put_on(&mut self, songs: Vec<Song>, guests: Guests) {
        let first = songs[0].id.clone();
        self.step(Input::PutOn {
            songs,
            at: 0,
            guests,
        });
        self.sound(&first);
    }

    /// The file of `id` comes and it begins.
    fn sound(&mut self, id: &str) {
        for effect in self.run.local(id) {
            self.note(effect);
        }
        let source = self.run.id_of(id);
        self.step(Input::Engine(EngineEvent::Started { id: source }));
    }

    /// The person taps the entry of `id`.
    pub(super) fn play(&mut self, id: &str) {
        let entries = self.run.core.queue();
        let entry = entries.entries().iter().find(|entry| entry.song.id == id);
        let key = entry.expect("in the queue").key;
        self.step(Input::Jump(key));
        self.sound(id);
    }

    /// The servers answer the last ask.
    pub(super) fn give(&mut self, songs: Vec<Song>) {
        let ask = self.asked.last().expect("asked").0;
        self.step(Input::Company {
            ask,
            songs,
            day: DAY,
        });
    }

    /// The person takes the entry of `id` out.
    pub(super) fn remove(&mut self, id: &str) {
        let queue = self.run.core.queue();
        let entry = queue.entries().iter().find(|entry| entry.song.id == id);
        let key = entry.expect("in the queue").key;
        self.step(Input::Edit(Edit::Remove { key }));
    }

    pub(super) fn like(&self) -> Option<&str> {
        self.asked.last().map(|(_, like)| like.as_str())
    }

    /// The queue's ids, a guest in upper case.
    pub(super) fn queue(&self) -> String {
        let queue = self.run.core.queue();
        let named = queue.entries().iter().map(|entry| match entry.guest {
            Some(_) => entry.song.id.to_uppercase(),
            None => entry.song.id.clone(),
        });
        named.collect::<Vec<_>>().join(" ")
    }

    pub(super) fn whys(&self) -> Vec<Guest> {
        let queue = self.run.core.queue();
        queue
            .entries()
            .iter()
            .filter_map(|entry| entry.guest)
            .collect()
    }
}

const LIST: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

#[test]
fn every_sixth_fourth_or_second_song_is_a_guest() {
    for (level, when, like, then) in [
        (Dj::Rare, "d", "e", "a b c d e X f g h"),
        (Dj::Sometimes, "b", "c", "a b c X d e f g h"),
        (Dj::Often, "a", "b", "a b X c d e f g h"),
    ] {
        let mut set = Set::new(level);
        set.put_on(own(&LIST), Guests::Welcome);
        for id in LIST.iter().take_while(|id| **id != when).skip(1) {
            set.play(id);
        }
        if when != "a" {
            set.play(when);
        }
        assert_eq!(set.like(), Some(like), "{level:?}: {:?}", set.asked);
        set.give(vec![fresh("x")]);
        assert_eq!(set.queue(), then, "{level:?}");
    }
}

#[test]
fn one_guest_ahead_and_the_next_after_as_many_own_songs() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    assert_eq!(set.asked.len(), 1, "a guest is ahead: {:?}", set.asked);
    set.play("x");
    assert_eq!(set.like(), Some("c"));
    set.give(vec![fresh("y")]);
    assert_eq!(set.queue(), "a b X c Y d e f g h");
}

#[test]
fn no_guest_while_off_unwelcome_or_repeating() {
    for (level, guests, repeat) in [
        (Dj::Off, Guests::Welcome, Repeat::Off),
        (Dj::Often, Guests::Never, Repeat::Off),
        (Dj::Often, Guests::Welcome, Repeat::All),
        (Dj::Often, Guests::Welcome, Repeat::One),
    ] {
        let mut set = Set::new(level);
        set.step(Input::Edit(Edit::Repeat(repeat)));
        set.put_on(own(&LIST), guests);
        set.play("b");
        assert!(set.asked.is_empty(), "{level:?} {guests:?} {repeat:?}");
    }
}

#[test]
fn a_mode_s_queue_takes_no_guests() {
    let mut set = Set::new(Dj::Often);
    set.step(Input::List {
        songs: own(&LIST),
        at: 0,
        how: crate::Start::Cut,
        pause: crate::core::Pause::End,
    });
    set.sound("a");
    assert!(set.asked.is_empty());
}

#[test]
fn no_guest_without_an_own_song_after_the_next() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b"]), Guests::Welcome);
    assert!(set.asked.is_empty());
}

#[test]
fn no_guest_inside_the_songs_to_play_next() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Never);
    set.step(Input::Edit(Edit::Add {
        songs: own(&["n", "m"]),
        spot: crate::Spot::Next,
    }));
    let queue = set.run.core.queue_mut();
    queue.own(Guests::Welcome);
    set.step(Input::Tick);
    assert!(set.asked.is_empty(), "{:?} {}", set.asked, set.queue());
}

#[test]
fn an_answer_that_comes_too_late_is_dropped() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    let (old, _) = set.asked[0].clone();

    // The next song began meanwhile.
    set.play("b");
    set.step(Input::Company {
        ask: old,
        songs: vec![fresh("x")],
        day: DAY,
    });
    assert!(!set.queue().contains('X'), "{}", set.queue());

    // Another list: the same.
    set.put_on(own(&["m", "n", "o"]), Guests::Welcome);
    set.step(Input::Company {
        ask: old,
        songs: vec![fresh("x")],
        day: DAY,
    });
    assert_eq!(set.queue(), "m n o");
}

#[test]
fn a_guest_is_no_neighbour_of_its_own_artist_nor_heard_lately() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c", "d"]), Guests::Welcome);
    let rated = Song {
        rating: 1,
        ..known("low", "low")
    };
    let today = Song {
        played: Some(iso(DAY)),
        ..known("today", "today")
    };
    set.give(vec![
        known("x", "b"),
        known("y", "c"),
        known("d", "d"),
        rated,
        today,
        fresh("z"),
    ]);
    assert_eq!(set.queue(), "a b Z c d");
}

#[test]
fn guests_take_turns_between_unheard_and_proven() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    let pool = || vec![known("plain", "plain"), loved("l"), fresh("n")];
    set.give(pool());
    set.play("b");
    set.play("n");
    set.give(pool());
    assert_eq!(set.queue(), "a b N c L d e f g h");
    assert_eq!(set.whys(), [Guest::NeverHeard, Guest::Loved]);
}

#[test]
fn a_song_not_heard_for_half_a_year_is_told_apart() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    let old = Song {
        played: Some(iso(DAY - 181)),
        ..known("old", "old")
    };
    set.give(vec![known("plain", "plain"), old]);
    assert_eq!(set.whys(), [Guest::LongAgo]);
}

#[test]
fn nothing_to_bring_is_tried_again_with_the_next_song() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(Vec::new());
    set.step(Input::Tick);
    assert_eq!(set.asked.len(), 1);
    set.play("b");
    assert_eq!(set.like(), Some("c"));
}

#[test]
fn a_guest_taken_out_is_not_replaced_at_once() {
    let mut set = Set::new(Dj::Sometimes);
    set.put_on(own(&LIST), Guests::Welcome);
    set.play("b");
    set.give(vec![fresh("x")]);
    let key = set.run.core.queue().entries()[3].key;
    set.step(Input::Edit(Edit::Remove { key }));
    assert_eq!(set.asked.len(), 1, "{:?}", set.asked);

    set.play("c");
    set.play("d");
    set.play("e");
    assert_eq!(set.like(), Some("f"));
}

#[test]
fn switching_off_takes_out_the_guests_to_come() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    set.run.local("x");

    let mut tuning = set.run.core.tuning;
    tuning.dj = Dj::Off;
    set.step(Input::Settings(tuning));
    assert_eq!(set.queue(), "a b c d e f g h");
}

#[test]
fn shuffling_takes_the_guests_out_and_brings_new_ones() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.step(Input::Edit(Edit::Shuffle { seed: 7 }));
    assert!(!set.queue().contains('X'), "{}", set.queue());
    assert_eq!(set.asked.len(), 2);
}

#[test]
fn a_kept_queue_brings_its_guests_back() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    let kept = set.run.core.kept();
    assert_eq!(kept.own().len(), 3, "guests are not what was put on");

    let text = serde_norway::to_string(&kept).unwrap();
    let mut again = Set::new(Dj::Often);
    again.step(Input::Restore(serde_norway::from_str(&text).unwrap()));
    assert_eq!(again.queue(), "a b X c");
    assert_eq!(again.whys(), [Guest::NeverHeard]);
}

#[test]
fn a_queue_of_an_older_file_takes_no_guests() {
    let text = "at: 0\nsongs: []\n";
    let kept: crate::core::Kept = serde_norway::from_str(text).unwrap();
    assert_eq!(kept.guests, Guests::Never);
}

#[test]
fn a_queue_the_person_adds_up_from_nothing_takes_guests() {
    let mut set = Set::new(Dj::Often);
    set.step(Input::Edit(Edit::Add {
        songs: own(&["a", "b", "c"]),
        spot: crate::Spot::End,
    }));
    assert_eq!(set.run.core.kept().guests, Guests::Welcome);
}

/// The queue laid aside last plays again.
fn take_up(set: &mut Set) {
    let id = set.run.core.begun()[0].id;
    set.step(Input::TakeUp(id));
}

fn off(set: &mut Set) {
    let mut tuning = set.run.core.tuning;
    tuning.dj = Dj::Off;
    set.step(Input::Settings(tuning));
}

fn on(set: &mut Set, level: Dj) {
    let mut tuning = set.run.core.tuning;
    tuning.dj = level;
    set.step(Input::Settings(tuning));
}

/// "a b X c …" laid aside, another list in its place.
fn laid_aside() -> Set {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c", "d"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    set.put_on(own(&["m", "n"]), Guests::Never);
    set
}

#[test]
fn switching_off_takes_the_guests_out_of_queues_laid_aside() {
    let mut set = laid_aside();
    off(&mut set);
    on(&mut set, Dj::Often);
    take_up(&mut set);
    assert_eq!(set.queue(), "a b c d");

    let mut set = laid_aside();
    off(&mut set);
    on(&mut set, Dj::Often);
    set.step(Input::Undo);
    assert_eq!(set.queue(), "a b c d");
}

#[test]
fn a_kept_guest_does_not_come_back_with_the_dj_off() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    let kept = set.run.core.kept();

    let mut again = Set::new(Dj::Off);
    again.step(Input::Restore(kept));
    assert_eq!(again.queue(), "a b c");
}

#[test]
fn a_guest_taken_out_does_not_come_back_into_that_list() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![fresh("x")]);
    let key = set.run.core.queue().entries()[2].key;
    set.step(Input::Edit(Edit::Remove { key }));

    set.play("b");
    set.give(vec![fresh("x")]);
    assert_eq!(set.queue(), "a b c d e f g h");

    // Also not after a restart with the queue.
    let kept = set.run.core.kept();
    let text = serde_norway::to_string(&kept).unwrap();
    let mut again = Set::new(Dj::Often);
    again.step(Input::Restore(serde_norway::from_str(&text).unwrap()));
    again.play("b");
    again.give(vec![fresh("x")]);
    assert!(!again.queue().contains('X'), "{}", again.queue());

    // Another list is another matter.
    set.put_on(own(&["m", "n", "o"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    assert_eq!(set.queue(), "m n X o");
}

#[test]
fn repeating_takes_the_guest_to_come_out() {
    for repeat in [Repeat::One, Repeat::All] {
        let mut set = Set::new(Dj::Often);
        set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
        set.give(vec![fresh("x")]);
        set.step(Input::Edit(Edit::Repeat(repeat)));
        assert_eq!(set.queue(), "a b c", "{repeat:?}");
    }
}

#[test]
fn a_guest_left_last_goes() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    let key = set.run.core.queue().entries()[3].key;
    set.step(Input::Edit(Edit::Remove { key }));
    assert_eq!(set.queue(), "a b");
}

#[test]
fn only_the_two_sorts_of_guests_come() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![known("plain", "plain")]);
    assert_eq!(set.queue(), "a b c d e f g h");
}

/// The reason the one song `song` is brought with, if it is.
fn brought(song: Song) -> Vec<Guest> {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![song]);
    set.whys()
}

/// A song heard `plays` times, `days` ago.
fn heard(plays: u32, days: i64) -> Song {
    Song {
        play_count: plays,
        played: Some(iso(DAY - days)),
        ..known("x", "x")
    }
}

#[test]
fn the_limits_of_the_two_sorts() {
    let rated = |rating: u8| Song {
        rating,
        ..heard(3, 30)
    };
    assert_eq!(brought(heard(5, 30)), [Guest::Often]);
    assert_eq!(brought(heard(4, 30)), []);
    assert_eq!(brought(rated(4)), [Guest::Loved]);
    assert_eq!(brought(rated(3)), []);
    assert_eq!(brought(heard(3, 181)), [Guest::LongAgo]);
    assert_eq!(brought(heard(3, 180)), []);
    // Heard yesterday is too lately, the day before is not.
    assert_eq!(brought(heard(9, 1)), []);
    assert_eq!(brought(heard(9, 2)), [Guest::Often]);
}

#[test]
fn a_song_heard_since_klang_started_is_no_guest() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b"]), Guests::Never);
    set.play("b");
    set.put_on(own(&["m", "n", "o"]), Guests::Welcome);
    set.give(vec![fresh("a")]);
    assert_eq!(set.queue(), "m n o");
}

#[test]
fn own_songs_count_from_where_the_list_was_put_on() {
    let mut set = Set::new(Dj::Sometimes);
    set.step(Input::PutOn {
        songs: own(&LIST),
        at: 3,
        guests: Guests::Welcome,
    });
    set.sound("d");
    assert!(set.asked.is_empty(), "{:?}", set.asked);
    set.play("e");
    assert_eq!(set.like(), Some("f"));
}

#[test]
fn a_queue_that_does_not_play_is_left_alone() {
    let mut set = Set::new(Dj::Off);
    set.put_on(own(&LIST), Guests::Welcome);
    set.step(Input::Stop);
    on(&mut set, Dj::Often);
    assert!(set.asked.is_empty(), "{:?}", set.asked);
}

#[test]
fn switching_off_also_takes_a_prepared_guest() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&LIST), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    set.run.picked("x", Transition::Gapless);
    let sounds = |set: &Set| {
        let scene = set.run.scene.as_ref().expect("a scene");
        scene.sources.iter().any(|source| source.track.id == "x")
    };
    assert!(sounds(&set), "the guest is prepared");

    off(&mut set);
    assert!(!sounds(&set), "the guest still follows");
}

#[test]
fn after_a_guest_was_taken_out_songs_are_counted_anew() {
    let mut set = Set::new(Dj::Sometimes);
    set.put_on(own(&LIST), Guests::Welcome);
    set.play("b");
    set.give(vec![fresh("x")]);
    let key = set.run.core.queue().entries()[3].key;
    set.step(Input::Edit(Edit::Remove { key }));
    set.play("c");
    set.play("d");
    assert_eq!(set.asked.len(), 1, "{:?}", set.asked);
}

#[test]
fn the_queues_of_the_last_run_load_without_guests_while_off() {
    let kept = {
        let mut set = laid_aside();
        let id = set.run.core.begun()[0].id;
        set.step(Input::TakeUp(id));
        set.run.core.kept()
    };

    let mut again = Set::new(Dj::Off);
    again.step(Input::LayAside(vec![kept]));
    on(&mut again, Dj::Often);
    take_up(&mut again);
    assert_eq!(again.queue(), "a b c d");
}

// A file changed by hand may name a guest's place twice.
#[test]
fn a_guest_named_twice_in_a_kept_queue_is_taken_out_once() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    let mut kept = set.run.core.kept();
    kept.invited.push(kept.invited[0]);

    let mut again = Set::new(Dj::Off);
    again.step(Input::Restore(kept));
    assert_eq!(again.queue(), "a b c");
}

#[test]
fn a_guest_heard_does_not_come_with_the_next_round() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("b");
    set.play("x");
    set.play("c");
    set.step(Input::Edit(Edit::Repeat(Repeat::All)));
    // What was played stays while the round lasts.
    assert_eq!(set.queue(), "a b X c");

    set.step(Input::Skip);
    assert_eq!(set.queue(), "a b c");
}

// Back while repeating, not to the first song: the guests ahead leave there too.
#[test]
fn a_guest_heard_does_not_come_after_a_jump_back() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("c");
    set.step(Input::Edit(Edit::Repeat(Repeat::All)));
    assert_eq!(set.queue(), "a b X c");

    set.play("b");
    assert_eq!(set.queue(), "a b c");
}

#[test]
fn a_round_does_not_begin_with_a_guest() {
    let mut set = Set::new(Dj::Often);
    set.put_on(own(&["a", "b", "c"]), Guests::Welcome);
    set.give(vec![fresh("x")]);
    set.play("c");
    for id in ["a", "b"] {
        let entries = set.run.core.queue();
        let entry = entries.entries().iter().find(|entry| entry.song.id == id);
        let key = entry.expect("in the queue").key;
        set.step(Input::Edit(Edit::Remove { key }));
    }
    assert_eq!(set.queue(), "X c");

    set.step(Input::Edit(Edit::Repeat(Repeat::All)));
    let next = set.run.core.next().map(|(song, _)| song.id);
    assert_ne!(next.as_deref(), Some("x"));
    set.step(Input::Skip);
    assert_eq!(set.queue(), "c");
}

#[test]
fn which_queue_takes_guests() {
    let mut set = Set::new(Dj::Off);
    set.put_on(own(&["a", "b"]), Guests::Never);
    assert!(!set.run.core.takes_guests());

    set.put_on(own(&["m", "n"]), Guests::Welcome);
    assert!(set.run.core.takes_guests());
    // Neither a stop nor repeating changes what the queue is.
    set.step(Input::Edit(Edit::Repeat(Repeat::All)));
    set.step(Input::Stop);
    assert!(set.run.core.takes_guests());
}
