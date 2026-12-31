//! What the player and its library may do differently on a real Navidrome than on a made-up
//! one: that of `tools/navidrome.sh`, which runs this (`tools/navidrome.sh test`). Each test
//! undoes what it changes. No two change the same thing.

use std::thread::sleep;
use std::time::{Duration, Instant};

use klang_player::connect::{Check, Problem, check};
use klang_player::{
    AlbumOrder, Library, LibraryError, Mark, Markable, Seeded, SettingsCell, Song, Station, today,
};

mod server;

use server::{Desk, PATIENCE, Relay, STEP, client, settings, url};

/// The internet radio the script gives the server.
const RADIO: &str = "Local Test";
/// Of the made-up library.
const SONGS_2020S: usize = 400;

/// A library of its own, its folder with it.
fn library(url: &str) -> (Library, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.yaml");
    let settings = settings(url);
    let library = Library::open(&settings, dir.path(), history).unwrap();
    library.follow_consent(&SettingsCell::new(settings));

    (library, dir)
}

fn album(library: &Library, name: &str) -> Vec<Song> {
    let albums = library
        .albums(AlbumOrder::AlphabeticalByName, 50, 0)
        .unwrap();
    let found = albums.iter().find(|album| album.name == name);
    library.album(&found.expect(name).id).unwrap().1
}

fn ids(songs: &[Song]) -> Vec<String> {
    songs.iter().map(|song| song.id.clone()).collect()
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_check_tells_what_is_wrong_with_the_server() {
    assert_eq!(check(&settings(&url())).navidrome, Check::Ok);

    let mut wrong = settings(&url());
    wrong.navidrome.password = "wrong".to_string();
    assert_eq!(check(&wrong).navidrome, Check::Failed(Problem::Rejected));

    // Nothing listens on port 1.
    let away = check(&settings("http://127.0.0.1:1")).navidrome;
    assert_eq!(away, Check::Failed(Problem::Unreachable));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_playlist_keeps_its_order_through_edits() {
    let (library, _dir) = library(&url());
    let songs = ids(&album(&library, "Slow Orchard"));
    let [a, b, c] = [&songs[0], &songs[1], &songs[2]].map(String::clone);
    // One song twice.
    let made = library
        .create_playlist("Order", &[a.clone(), b.clone(), a.clone()])
        .unwrap();
    let order = || ids(&library.playlist(&made.id).unwrap().1);

    library
        .add_to_playlist(&made.id, std::slice::from_ref(&c))
        .unwrap();
    assert_eq!(order(), [&a, &b, &a, &c].map(String::clone));
    library.move_in_playlist(&made.id, 3, 1, &c).unwrap();
    assert_eq!(order(), [&a, &c, &b, &a].map(String::clone));
    library.remove_from_playlist(&made.id, 3, &a).unwrap();
    assert_eq!(order(), [&a, &c, &b].map(String::clone));
    let stale = library.remove_from_playlist(&made.id, 0, &b);
    assert_eq!(stale, Err(LibraryError::PlaylistChanged));
    assert_eq!(order().len(), 3);

    library.delete_playlist(&made.id).unwrap();
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_search_forgives_a_typo_once_the_names_are_in() {
    let desk = Desk::new();
    let library = desk.player.library();
    let titles = |songs: Vec<Song>| songs.into_iter().map(|song| song.title).collect::<Vec<_>>();

    // The list of every name, fetched in the background through the server's empty search.
    let end = Instant::now() + PATIENCE;
    while library.search_own("Short 400", 5).songs.is_empty() {
        assert!(Instant::now() < end, "the names never came");
        sleep(STEP);
    }

    let own = titles(library.search_own("Nigt Drive", 5).songs);
    assert_eq!(own.first().map(String::as_str), Some("Night Drive"));
    let merged = titles(library.search("Nigt Drive", 5).unwrap().songs);
    assert_eq!(merged.first().map(String::as_str), Some("Night Drive"));
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn newest_albums_and_the_librarys_stations_come_from_the_server() {
    let (library, _dir) = library(&url());
    let newest = library.albums(AlbumOrder::Newest, 20, 0).unwrap();
    assert!(newest.iter().any(|album| album.name == "Many Small Things"));
    library.albums(AlbumOrder::Recent, 20, 0).unwrap();

    let day = today();
    let listed = library.stations(day).unwrap();
    let of = |station: Station| listed.iter().find(|one| one.station == station);
    for station in [Station::Mixed, Station::Fresh, Station::Decade(2020)] {
        assert!(of(station).is_some(), "{station:?} of {listed:?}");
        assert!(!library.station_pool(station, day).unwrap().is_empty());
    }
    assert_eq!(of(Station::Decade(2020)).unwrap().songs, Some(SONGS_2020S));
    let decade = library.station_pool(Station::Decade(2020), day).unwrap();
    let out = decade
        .iter()
        .filter(|song| song.year.is_none_or(|y| y < 2020));
    assert_eq!(out.count(), 0);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_heart_and_stars_reach_the_loved_station() {
    let (library, _dir) = library(&url());
    let songs = album(&library, "Neon Harbour");
    let (hearted, rated) = (&songs[2], &songs[3]);
    let day = today();
    let album_id = rated.album_id.clone();

    library
        .mark(Markable::Song, &hearted.id, Mark::Starred)
        .unwrap();
    library
        .mark(Markable::Song, &rated.id, Mark::Rated(5))
        .unwrap();
    library
        .mark(Markable::Album, &album_id, Mark::Rated(5))
        .unwrap();
    let loved = ids(&library.station_pool(Station::Loved, day).unwrap());
    let read = client();
    let (heart, stars) = (
        read.song(&hearted.id).unwrap().starred,
        read.song(&rated.id).unwrap().rating,
    );

    library
        .mark(Markable::Song, &hearted.id, Mark::Unstarred)
        .unwrap();
    for (what, id) in [(Markable::Song, &rated.id), (Markable::Album, &album_id)] {
        library.mark(what, id, Mark::Rated(0)).unwrap();
    }

    assert_eq!((heart, stars), (true, 5));
    assert!(loved.contains(&hearted.id), "{loved:?}");
    assert!(loved.contains(&rated.id), "{loved:?}");
}

/// Without AudioMuse-AI the songs after a radio's first are random ones of the server.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_radio_from_an_album_goes_on() {
    let desk = Desk::new();
    let songs = album(desk.player.library(), "Glass Rooms");
    let first = songs[0].clone();

    let seeds = Seeded::new(ids(&songs));
    desk.player.put_on_endless(first.clone(), Box::new(seeds));
    desk.hears(&first, 1.0);
    let status = desk.until("a song to come", |status| status.next.is_some());
    desk.player.stop();

    assert_ne!(status.next.expect("next").0.id, first.id);
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn the_servers_internet_radios_are_listed() {
    let (library, _dir) = library(&url());

    let radios = library.internet_radios().unwrap();

    let ours = radios.iter().find(|radio| radio.name == RADIO);
    assert!(ours.is_some(), "{radios:?}");
}

#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_server_that_goes_away_and_comes_back_is_used_again() {
    let relay = Relay::new();
    let (library, _dir) = library(&relay.url);
    let songs = album(&library, "Paper Moons");
    library.rules_page(None).unwrap();

    relay.cut();
    let gone = library.albums(AlbumOrder::Newest, 5, 0);
    assert!(matches!(gone, Err(LibraryError::Navidrome(_))), "{gone:?}");
    assert!(library.fetch(&songs[0]).is_err());
    let checked = check(&settings(&relay.url)).navidrome;
    assert!(matches!(checked, Check::Failed(_)), "{checked:?}");

    relay.mend();
    assert_eq!(library.albums(AlbumOrder::Newest, 5, 0).unwrap().len(), 5);
    assert!(library.fetch(&songs[0]).is_ok());
    // The sign-in of the rules is still held.
    library.rules_page(None).unwrap();
}

/// The player, not only its library: a song asked for while the server was away plays once
/// it is back and asked for again.
#[test]
#[ignore = "needs the local Navidrome: tools/navidrome.sh test"]
fn a_song_plays_after_the_server_came_back() {
    let desk = Desk::new();
    let song = desk.song("Stairwell");

    desk.relay.cut();
    desk.put_on(&[&song]);
    sleep(Duration::from_secs(3));
    assert!(desk.player.status().position_s < 0.1);
    desk.relay.mend();
    desk.put_on(&[&song]);

    desk.hears(&song, 2.0);
}
