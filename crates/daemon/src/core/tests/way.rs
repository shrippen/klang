//! A way from one end to another, on the demo library.

use super::*;
use klang_player::{AlbumOrder, Song};
use klang_wire::{WayBy, WayEnd, What};

const WAY: Property = Property::Library(Found::Way);
const LENGTH: usize = 10;

fn end(what: What, id: &str) -> WayEnd {
    WayEnd {
        what,
        id: id.to_string(),
    }
}

/// The way's song ids and whether both ends are one song.
fn way(core: &mut Core, from: WayEnd, to: WayEnd) -> (Vec<String>, bool) {
    way_by(core, from, to, WayBy::AudioMuse)
}

fn way_by(core: &mut Core, from: WayEnd, to: WayEnd, by: WayBy) -> (Vec<String>, bool) {
    core.load_way(from, to, LENGTH, by);
    let updates = poll_reports(core, 1);
    let text = updates.iter().find_map(|u| value_of(u, WAY));
    let told: Value = serde_json::from_str(text.expect("the way came")).unwrap();
    let ids = told["songs"].as_array().unwrap().iter();
    let ids = ids.map(|song| song["id"].as_str().unwrap().to_string());
    (ids.collect(), told["same"].as_bool().unwrap())
}

/// The first songs of two albums of different artists.
fn two_songs(core: &Core) -> (Song, (Song, String)) {
    let library = core.library().unwrap();
    let albums = library.albums(AlbumOrder::Frequent, 20, 0).unwrap();
    let other = albums
        .iter()
        .find(|a| a.artist != albums[0].artist)
        .unwrap();
    let first = |id: &str| library.album(id).unwrap().1.remove(0);
    let theirs = (first(&other.id), other.artist_id.clone());
    (first(&albums[0].id), theirs)
}

#[test]
fn a_way_begins_and_ends_on_its_ends_and_is_no_longer_than_asked() {
    let (_dir, mut core) = demo_core();
    let (from, (to, _)) = two_songs(&core);
    let (ids, same) = way(
        &mut core,
        end(What::Song, &from.id),
        end(What::Song, &to.id),
    );

    assert!(!same);
    assert_eq!(ids.len(), LENGTH);
    assert_eq!((ids.first(), ids.last()), (Some(&from.id), Some(&to.id)));
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "a song twice: {ids:?}");
}

#[test]
fn an_album_and_an_artist_stand_with_their_most_played_song() {
    let (_dir, mut core) = demo_core();
    let (from, (_, artist)) = two_songs(&core);
    let library = core.library().unwrap();
    let most = |songs: Vec<Song>| songs.iter().map(|song| song.play_count).max().unwrap();
    let album_most = most(library.album(&from.album_id).unwrap().1);
    let artist_albums = library.artist(&artist).unwrap().1;
    let theirs = artist_albums
        .iter()
        .flat_map(|album| library.album(&album.id).unwrap().1);
    let artist_most = most(theirs.collect());

    let (ids, _) = way(
        &mut core,
        end(What::Album, &from.album_id),
        end(What::Artist, &artist),
    );
    let first = library.song(&ids[0]).unwrap();
    let last = library.song(ids.last().unwrap()).unwrap();

    assert_eq!(
        (first.album_id, first.play_count),
        (from.album_id, album_most)
    );
    let by_them = last.album_artists.iter().any(|person| person.id == artist);
    assert!(by_them, "{last:?}");
    assert_eq!(last.play_count, artist_most);
}

#[test]
fn the_same_song_at_both_ends_has_no_way() {
    let (_dir, mut core) = demo_core();
    let (from, _) = two_songs(&core);
    let ends = || end(What::Song, &from.id);
    let found = way(&mut core, ends(), ends());

    assert_eq!(found, (Vec::new(), true));
}

#[test]
fn a_way_of_navidrome_keeps_its_ends_and_is_another_one() {
    let (_dir, mut core) = demo_core();
    let (from, (to, _)) = two_songs(&core);
    let ends = || (end(What::Song, &from.id), end(What::Song, &to.id));

    let (a, b) = ends();
    let (theirs, same) = way_by(&mut core, a, b, WayBy::Navidrome);
    let (a, b) = ends();
    let (sound, _) = way(&mut core, a, b);

    assert!(!same);
    assert_eq!(theirs.len(), LENGTH);
    assert_eq!(
        (theirs.first(), theirs.last()),
        (Some(&from.id), Some(&to.id))
    );
    assert_ne!(theirs, sound);
}

/// What the old server answers is no way through the new one's library.
#[test]
fn a_way_on_its_way_ends_with_the_server_it_was_asked_of() {
    let (_dir, mut core) = demo_core();
    let (from, (to, _)) = two_songs(&core);
    let id = core.load_way(
        end(What::Song, &from.id),
        end(What::Song, &to.id),
        LENGTH,
        WayBy::Navidrome,
    );

    core.connect();
    let updates = poll_reports(&mut core, 1);

    assert!(
        updates.iter().all(|u| value_of(u, WAY).is_none()),
        "{updates:?}"
    );
    assert!(updates.contains(&tell::loaded(
        Ticket {
            id,
            kind: Kind::Way
        },
        Outcome::Replaced
    )));
}
