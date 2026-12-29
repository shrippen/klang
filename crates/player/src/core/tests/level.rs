//! `smart` loudness: the album's value while a song stands next to its album neighbour.

use super::*;
use crate::core::{Edit, Pause};

const TRACK_DB: f32 = -4.0;
const ALBUM_DB: f32 = -7.0;

/// Track `number` of `album`, with both values.
fn of(id: &str, album: &str, number: u32) -> Song {
    Song {
        album_id: album.into(),
        track: Some(number),
        gain: Some(ReplayGain {
            track_db: Some(TRACK_DB),
            album_db: Some(ALBUM_DB),
            ..ReplayGain::default()
        }),
        ..song(id)
    }
}

fn arrives(run: &mut Run, song: &Song) {
    run.step(Input::Local {
        piece: Piece::Song(song.clone()),
        path: path(&song.id),
        growing: None,
    });
}

/// `songs` put on from the one at `at`, which begins.
fn smart(songs: &[Song], at: usize) -> Run {
    let mut run = Run::new();
    run.step(Input::Settings(tuned(Loudness::Smart, CROSSFADE_S)));
    run.step(Input::List {
        songs: songs.to_vec(),
        at,
        how: Start::Cut,
        pause: Pause::Keep,
    });
    arrives(&mut run, &songs[at]);
    let id = run.id_of(&songs[at].id);
    run.engine(EngineEvent::Started { id });
    run
}

/// The last ask answered with `song`; its correction as it waits.
fn follows(run: &mut Run, song: &Song) -> f32 {
    let ask = *run.asks.last().expect("asked");
    run.step(Input::Picked {
        ask,
        song: song.clone(),
        path: path(&song.id),
        transition: Transition::Gapless,
        made: Made::Gapless,
    });
    gain_of(run, &song.id)
}

#[test]
fn an_album_in_one_piece_keeps_the_albums_value_to_its_last_song() {
    let album = [of("a", "x", 1), of("b", "x", 2), of("c", "x", 3)];

    let mut run = smart(&album, 0);
    assert_eq!(gain_of(&run, "a"), ALBUM_DB, "the first");
    assert_eq!(follows(&mut run, &album[1]), ALBUM_DB);

    let run = smart(&album, 2);
    assert_eq!(gain_of(&run, "c"), ALBUM_DB, "the last");
}

#[test]
fn a_mixed_list_and_a_single_song_get_the_tracks_value() {
    let mixed = [of("a", "x", 1), of("b", "y", 2), of("c", "x", 2)];
    let mut run = smart(&mixed, 0);
    assert_eq!(gain_of(&run, "a"), TRACK_DB);
    assert_eq!(follows(&mut run, &mixed[1]), TRACK_DB);

    let run = smart(&mixed[..1], 0);
    assert_eq!(gain_of(&run, "a"), TRACK_DB, "alone");
}

#[test]
fn a_single_song_after_an_album_gets_its_own_value() {
    let list = [of("a", "x", 1), of("b", "x", 2), of("c", "y", 5)];
    let mut run = smart(&list, 1);
    assert_eq!(gain_of(&run, "b"), ALBUM_DB);
    assert_eq!(follows(&mut run, &list[2]), TRACK_DB);
}

#[test]
fn a_missing_value_is_stood_in_for_by_the_other() {
    let without = |mut song: Song, loudness: Loudness| {
        let gain = song.gain.as_mut().expect("has one");
        match loudness {
            Loudness::Album => gain.album_db = None,
            _ => gain.track_db = None,
        }
        song
    };

    let album = [without(of("a", "x", 1), Loudness::Album), of("b", "x", 2)];
    assert_eq!(gain_of(&smart(&album, 0), "a"), TRACK_DB);

    let alone = [without(of("a", "x", 1), Loudness::Track)];
    assert_eq!(gain_of(&smart(&alone, 0), "a"), ALBUM_DB);
}

#[test]
fn what_plays_keeps_its_value_and_what_waits_follows_the_queue() {
    let list = [of("a", "x", 1), of("b", "x", 2)];
    let mut run = smart(&list, 0);
    assert_eq!(follows(&mut run, &list[1]), ALBUM_DB);

    let key = run.core.queue().entries()[1].key;
    run.step(Input::Edit(Edit::Remove { key }));
    assert_eq!(gain_of(&run, "a"), ALBUM_DB, "begun");

    // `c` waits behind `y`, at home with `d` until that goes.
    let list = [of("y", "y", 1), of("c", "x", 1), of("d", "x", 2)];
    let mut run = smart(&list, 0);
    assert_eq!(follows(&mut run, &list[1]), ALBUM_DB);
    let key = run.core.queue().entries()[2].key;
    run.step(Input::Edit(Edit::Remove { key }));
    assert_eq!(gain_of(&run, "c"), TRACK_DB, "waiting");
}

#[test]
fn an_album_without_numbers_goes_by_its_list() {
    let mut list = [of("a", "x", 1), of("b", "x", 2)];
    for song in &mut list {
        song.track = None;
    }
    let mut run = smart(&list, 0);
    assert_eq!(gain_of(&run, "a"), TRACK_DB);

    run.step(Input::AlbumPair {
        first: "a".into(),
        then: "b".into(),
    });
    assert_eq!(gain_of(&run, "a"), TRACK_DB, "begun");
    assert_eq!(follows(&mut run, &list[1]), ALBUM_DB);
}

#[test]
fn switching_to_smart_levels_what_plays_at_once() {
    let album = [of("a", "x", 1), of("b", "x", 2)];
    let mut run = smart(&album, 0);
    run.step(Input::Settings(tuned(Loudness::Track, CROSSFADE_S)));
    assert_eq!(gain_of(&run, "a"), TRACK_DB);

    run.step(Input::Settings(tuned(Loudness::Smart, CROSSFADE_S)));
    assert_eq!(gain_of(&run, "a"), ALBUM_DB);
}
