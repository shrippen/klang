//! The DJ's modes: what each asks for, which songs it takes, and what stays common to all.

use klang_navidrome::Song;

use super::dj::{Set, fresh, known, own};
use crate::core::{Ask, Guest, Guests};
use crate::settings::{Dj, DjMode};

fn set(mode: DjMode) -> Set {
    let mut set = Set::new(Dj::Often);
    set.run.core.tuning.dj_mode = mode;
    set
}

/// a plays, b follows, c after it: the guest is to be like b and go before c.
fn asked(mode: DjMode, songs: Vec<Song>) -> Set {
    let mut set = set(mode);
    set.put_on(songs, Guests::Welcome);
    set
}

fn in_year(id: &str, year: u32) -> Song {
    Song {
        year: Some(year),
        ..known(id, id)
    }
}

#[test]
fn each_mode_asks_the_servers_its_own_question() {
    let cases = [
        (DjMode::Discover, Ask::Company),
        (DjMode::Similar, Ask::Sound),
        (DjMode::SameArtist, Ask::Artist("b".into())),
        (DjMode::SameTime, Ask::Sound),
        (DjMode::Bridge, Ask::Way("c".into())),
        (DjMode::Mood, Ask::Sound),
    ];
    for (mode, ask) in cases {
        let songs = ["a", "b", "c"].map(|id| in_year(id, 1990));
        let set = asked(mode, songs.to_vec());
        assert_eq!(set.asks.last(), Some(&ask), "{mode:?}");
    }
}

#[test]
fn similar_takes_the_nearest_however_often_heard() {
    let mut set = asked(DjMode::Similar, own(&["a", "b", "c"]));
    let today = Song {
        play_count: 99,
        played: Some("2027-06-30T10:00:00Z".into()),
        ..known("near", "near")
    };
    set.give(vec![today, fresh("far")]);

    assert_eq!(set.queue(), "a b NEAR c");
    assert_eq!(set.whys(), [Guest::Similar]);
}

#[test]
fn what_no_mode_brings() {
    for mode in [DjMode::Similar, DjMode::Mood, DjMode::Bridge] {
        let mut set = asked(mode, own(&["a", "b", "c"]));
        let hated = Song {
            rating: 1,
            ..fresh("hated")
        };
        set.give(vec![known("a", "x"), known("new", "c"), hated]);

        assert_eq!(set.queue(), "a b c", "{mode:?}");
    }
}

#[test]
fn the_same_artist_may_stand_beside_itself() {
    let mut set = asked(DjMode::SameArtist, own(&["a", "b", "c"]));
    set.give(vec![known("other", "x"), known("more", "b")]);

    assert_eq!(set.queue(), "a b MORE c");
    assert_eq!(set.whys(), [Guest::SameArtist]);
}

#[test]
fn the_same_time_is_three_years_at_most() {
    let songs = vec![in_year("a", 1990), in_year("b", 1990), in_year("c", 1990)];
    let mut set = asked(DjMode::SameTime, songs);
    let unknown = known("none", "none");
    set.give(vec![in_year("old", 1986), unknown, in_year("near", 1993)]);

    assert_eq!(set.queue(), "a b NEAR c");
    assert_eq!(set.whys(), [Guest::SameTime]);
}

#[test]
fn a_song_without_a_year_has_no_time_to_share() {
    let mut set = asked(DjMode::SameTime, own(&["a", "b", "c"]));
    set.give(vec![in_year("x", 1990)]);

    assert_eq!(set.queue(), "a b c");
}

#[test]
fn a_bridge_takes_the_middle_of_the_way() {
    let mut set = asked(DjMode::Bridge, own(&["a", "b", "c"]));
    // The way's ends are queued and drop out.
    set.give(own(&["b", "x", "y", "z", "c"]));

    assert_eq!(set.queue(), "a b Y c");
    assert_eq!(set.whys(), [Guest::Bridge]);
}

#[test]
fn the_mood_brings_three_and_no_artist_twice_in_a_row() {
    let mut set = asked(DjMode::Mood, own(&["a", "b", "c"]));
    let songs = vec![
        known("x", "one"),
        known("y", "one"),
        known("z", "two"),
        known("x", "one"),
        known("w", "one"),
        known("v", "three"),
    ];
    set.give(songs);

    assert_eq!(set.queue(), "a b X Z W c");
}

/// The guests are one visit: none is asked for between them.
#[test]
fn the_list_goes_on_after_the_mood() {
    let mut set = asked(DjMode::Mood, own(&["a", "b", "c", "d", "e"]));
    set.give(own(&["x", "y", "z"]));
    assert_eq!(set.queue(), "a b X Y Z c d e");

    for id in ["b", "x", "y"] {
        set.play(id);
    }
    assert_eq!(set.asks.len(), 1);

    // One own song between the visits: the next guests are like it.
    set.play("z");
    assert_eq!(set.like(), Some("c"));
    set.give(own(&["p", "q", "r"]));
    assert_eq!(set.queue(), "a b X Y Z c P Q R d e");
}

#[test]
fn another_mode_takes_the_guests_to_come_and_asks_anew() {
    let mut set = asked(DjMode::Similar, own(&["a", "b", "c"]));
    set.give(own(&["x"]));
    assert_eq!(set.queue(), "a b X c");

    let mut tuning = set.run.core.tuning;
    tuning.dj_mode = DjMode::Bridge;
    set.step(crate::core::Input::Settings(tuning));

    assert_eq!(set.queue(), "a b c");
    assert_eq!(set.asks.last(), Some(&Ask::Way("c".into())));
}

#[test]
fn a_guest_taken_out_of_a_visit_stays_out() {
    let mut set = asked(DjMode::Mood, own(&["a", "b", "c"]));
    set.give(own(&["x", "y", "z"]));

    set.remove("y");

    assert_eq!(set.queue(), "a b X Z c");
    assert_eq!(set.asks.len(), 1);
}

/// "Air feat. Beck" is by Air; another band called Air is not.
#[test]
fn the_same_artist_is_told_by_id() {
    let by = |id: &str, artist: &str, ids: &[&str]| Song {
        artists: ids
            .iter()
            .map(|id| klang_navidrome::Person {
                id: id.to_string(),
                name: String::new(),
            })
            .collect(),
        ..known(id, artist)
    };
    let songs = vec![
        by("a", "x", &["x"]),
        by("b", "Air feat. Beck", &["air", "beck"]),
        by("c", "y", &["y"]),
    ];
    let mut set = asked(DjMode::SameArtist, songs);
    set.give(vec![
        by("namesake", "Air feat. Beck", &["other"]),
        by("more", "Air", &["air"]),
    ]);

    assert_eq!(set.queue(), "a b MORE c");
}
