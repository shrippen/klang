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

/// `a` of an album, heard for 40 s at the album's value, its neighbour taken out since;
/// then other music is put on, whose file is still on its way.
fn replaced_mid_song() -> Run {
    let album = [of("a", "x", 1), of("b", "x", 2)];
    let mut run = Run::new();
    run.step(Input::Settings(tuned(Loudness::Smart, CROSSFADE_S)));
    run.step(Input::PutOn {
        songs: album.to_vec(),
        at: 0,
        guests: Guests::Never,
    });
    arrives(&mut run, &album[0]);
    let id = run.id_of("a");
    run.engine(EngineEvent::Started { id: id.clone() });
    run.step(Input::Position { id, seconds: 40.0 });
    let key = run.core.queue().entries()[1].key;
    run.step(Input::Edit(Edit::Remove { key }));
    run.step(Input::PutOn {
        songs: vec![of("y", "y", 1)],
        at: 0,
        guests: Guests::Never,
    });
    run
}

#[test]
fn an_undo_leaves_the_song_still_sounding_at_its_value() {
    let mut run = replaced_mid_song();
    let before = run.id_of("a");

    run.step(Input::Undo);

    assert_ne!(run.id_of("a"), before, "placed anew");
    assert_eq!(gain_of(&run, "a"), ALBUM_DB);
}

#[test]
fn taking_up_the_song_still_sounding_leaves_its_value() {
    let mut run = replaced_mid_song();
    let before = run.id_of("a");
    let id = run.core.begun()[0].id;

    run.step(Input::TakeUp(id));

    assert_ne!(run.id_of("a"), before, "placed anew");
    assert_eq!(gain_of(&run, "a"), ALBUM_DB);
}

/// Put on anew it begins anew, though both stand at 0 s.
#[test]
fn an_album_put_on_over_its_first_song_is_levelled_as_one() {
    let album = [of("a", "x", 1), of("b", "x", 2)];
    let mut run = smart(&album[..1], 0);
    assert_eq!(gain_of(&run, "a"), TRACK_DB);

    run.step(Input::PutOn {
        songs: album.to_vec(),
        at: 0,
        guests: Guests::Never,
    });

    assert_eq!(gain_of(&run, "a"), ALBUM_DB);
}

/// The new source begins where the engine has rendered to: what is under way is heard out,
/// and nothing of it twice.
#[test]
fn an_undo_goes_on_where_the_song_is_rendered_to() {
    let mut run = replaced_mid_song();
    run.step(Input::Ahead(0.4));

    run.step(Input::Undo);

    let scene = run.scene.as_ref().expect("a scene");
    assert_eq!(scene.sources[0].start_s, 40.4);
    assert_eq!(gain_of(&run, "a"), ALBUM_DB, "as it sounds");
}
