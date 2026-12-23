use std::cell::RefCell;
use std::time::{Duration, Instant};

use klang_navidrome::Person;

use super::*;

/// A round hour, far from the edges.
const NOW: i64 = 500_000 * HOUR_S;

fn listen(song: &str, album: &str, artist: &str, at: i64, seconds: f64) -> Listen {
    Listen {
        year: 2026,
        album_id: album.into(),
        seconds,
        song_id: Some(song.into()),
        artist: Some(artist.into()),
        at: Some(at),
    }
}

fn old(album: &str) -> Listen {
    Listen {
        year: 2025,
        album_id: album.into(),
        seconds: 100.0,
        song_id: None,
        artist: None,
        at: None,
    }
}

/// Album `id` has the songs `<id>1` and `<id>2`, by the artist "X<id>".
fn albums(id: &str) -> Result<(Album, Vec<Song>), Error> {
    if id == "gone" {
        return Err(Error::NotFound);
    }
    let song = |n| Song {
        id: format!("{id}{n}"),
        title: format!("Title {id}{n}"),
        artist: format!("X{id}"),
        album_id: id.into(),
        artists: vec![Person {
            id: format!("X{id}"),
            name: format!("X{id}"),
        }],
        ..Song::default()
    };
    Ok((Album::default(), vec![song(1), song(2)]))
}

fn looked(log: &[Listen], from: i64, to: i64) -> LookBack {
    resolve(tally(log, from, to), SONGS, albums).unwrap()
}

#[test]
fn songs_artists_and_hours_of_the_span() {
    let log = [
        old("a"),
        listen("a1", "a", "Xa", NOW + 10, 100.0),
        listen("a2", "a", "Xa", NOW + 200, 300.0),
        listen("a1", "a", "Xa", NOW + HOUR_S, 100.0),
        listen("b1", "b", "Xb", NOW + HOUR_S + 5, 50.0),
        // Outside: before and at the end.
        listen("b2", "b", "Xb", NOW - 1, 999.0),
        listen("b2", "b", "Xb", NOW + 2 * HOUR_S, 999.0),
    ];
    let back = looked(&log, NOW, NOW + 2 * HOUR_S);

    let songs: Vec<(&str, u32, f64)> = back
        .songs
        .iter()
        .map(|s| (s.song.id.as_str(), s.plays, s.seconds))
        .collect();
    assert_eq!(songs, [("a1", 2, 200.0), ("a2", 1, 300.0), ("b1", 1, 50.0)]);
    assert_eq!(back.song_count, 3);
    let artists: Vec<(&str, &str, u32)> = back
        .artists
        .iter()
        .map(|a| (a.name.as_str(), a.id.as_str(), a.plays))
        .collect();
    assert_eq!(artists, [("Xa", "Xa", 3), ("Xb", "Xb", 1)]);
    let hours: Vec<(i64, f64)> = back.hours.iter().map(|h| (h.at, h.seconds)).collect();
    assert_eq!(hours, [(NOW, 400.0), (NOW + HOUR_S, 150.0)]);
    assert_eq!(back.first, Some(NOW - 1));
}

#[test]
fn a_gone_song_counts_in_hours_but_is_not_named() {
    let log = [
        listen("x", "gone", "Gone", NOW, 100.0),
        listen("a9", "a", "Xa", NOW, 100.0),
    ];
    let back = looked(&log, NOW, NOW + HOUR_S);
    assert!(back.songs.is_empty());
    assert_eq!(back.song_count, 2);
    assert_eq!(back.hours[0].seconds, 200.0);
    assert_eq!(back.artists.len(), 2);
}

/// One request per album, only for the albums of what is shown; other failures are told.
#[test]
fn each_album_is_asked_once_and_a_failure_is_told() {
    let log: Vec<Listen> = (0..300)
        .map(|i| {
            let album = format!("al{i}");
            listen(
                &format!("{album}1"),
                &album,
                "Ada",
                NOW,
                1000.0 - f64::from(i),
            )
        })
        .chain([listen("al01", "al0", "Ada", NOW, 5.0)])
        .collect();
    let asked = RefCell::new(Vec::new());
    let back = resolve(tally(&log, NOW, NOW + HOUR_S), SONGS, |id| {
        asked.borrow_mut().push(id.to_string());
        albums(id)
    })
    .unwrap();
    assert_eq!(back.songs.len(), 100);
    assert_eq!(back.song_count, 300);
    assert_eq!(asked.borrow().len(), 100);

    let down = |_: &str| Err(Error::Navidrome("timed out".into()));
    assert!(resolve(tally(&log, NOW, NOW + HOUR_S), SONGS, down).is_err());
}

/// One sentence on the start page must not cost a request per album.
#[test]
fn without_names_no_album_is_asked() {
    let log = [listen("a1", "a", "Xa", NOW, 100.0)];
    let down = |id: &str| panic!("asked for {id}");
    let back = resolve(tally(&log, NOW, NOW + HOUR_S), 0, down).unwrap();

    assert_eq!((back.songs.len(), back.song_count), (0, 1));
    assert_eq!(
        (back.artists[0].name.as_str(), back.artists[0].id.as_str()),
        ("Xa", "")
    );
    assert_eq!(back.hours.len(), 1);
}

#[test]
fn the_span_before_counts_only_if_the_log_covers_it() {
    let log = [
        listen("a1", "a", "Xa", NOW - 2 * HOUR_S, 10.0),
        listen("a1", "a", "Xa", NOW - 10, 20.0),
        listen("a1", "a", "Xa", NOW, 40.0),
    ];
    assert_eq!(looked(&log, NOW, NOW + HOUR_S).before, Some(20.0));
    assert_eq!(looked(&log, NOW, NOW + 3 * HOUR_S).before, None);
    assert_eq!(looked(&log, 0, NOW + HOUR_S).before, None);
}

#[test]
fn a_hundred_thousand_entries_are_quick() {
    let log: Vec<Listen> = (0..100_000_i64)
        .map(|i| {
            let song = format!("s{}", i % 5000);
            let album = format!("al{}", i % 400);
            listen(
                &song,
                &album,
                &format!("A{}", i % 120),
                NOW + i * 200,
                180.0,
            )
        })
        .collect();
    let started = Instant::now();
    let tally = tally(&log, 0, i64::MAX / 4);
    assert_eq!(tally.songs.len(), 5000);
    // Generous: the goal is 200 ms, this is a loaded machine and a debug build.
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}
