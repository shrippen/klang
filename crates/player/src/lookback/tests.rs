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
        radio: false,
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
        radio: false,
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
    let album = Album {
        id: id.into(),
        ..Album::default()
    };
    Ok((album, vec![song(1), song(2)]))
}

fn looked(log: &[Listen], from: i64, to: i64) -> LookBack {
    resolve(tally(log, from, to, None), MOST_NAMED, albums).unwrap()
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
    let back = resolve(tally(&log, NOW, NOW + HOUR_S, None), MOST_NAMED, |id| {
        asked.borrow_mut().push(id.to_string());
        albums(id)
    })
    .unwrap();
    assert_eq!(back.songs.len(), 100);
    assert_eq!(back.song_count, 300);
    assert_eq!(asked.borrow().len(), 100);

    let down = |_: &str| Err(Error::Navidrome("timed out".into()));
    assert!(resolve(tally(&log, NOW, NOW + HOUR_S, None), MOST_NAMED, down).is_err());
}

/// One sentence on the start page must not cost a request per album.
#[test]
fn without_names_no_album_is_asked() {
    let log = [listen("a1", "a", "Xa", NOW, 100.0)];
    let down = |id: &str| panic!("asked for {id}");
    let back = resolve(tally(&log, NOW, NOW + HOUR_S, None), 0, down).unwrap();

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
    let tally = tally(&log, 0, i64::MAX / 4, None);
    assert_eq!(tally.songs.len(), 5000);
    // Generous: the goal is 200 ms, this is a loaded machine and a debug build.
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

/// Albums are counted from the log, not from the songs named.
#[test]
fn the_longest_album_is_first_though_its_songs_are_not() {
    let mut log: Vec<Listen> = (0..20)
        .map(|i| {
            listen(
                &format!("al{i}1"),
                &format!("al{i}"),
                "Ada",
                NOW + i % 2,
                180.0,
            )
        })
        .chain((0..20).map(|i| listen(&format!("al{i}1"), &format!("al{i}"), "Ada", NOW, 180.0)))
        .collect();
    log.push(listen("long1", "long", "Bo", NOW, 3600.0));
    log.push(listen("long2", "long", "Bo", NOW, 3600.0));

    let back = resolve(tally(&log, NOW, NOW + HOUR_S, None), 5, albums).unwrap();
    let first = &back.albums[0];
    assert_eq!(
        (first.album.id.as_str(), first.plays, first.seconds),
        ("long", 2, 7200.0)
    );
    assert_eq!((back.songs.len(), back.albums.len()), (5, 5));
}

/// The server gave an album a new id: song and artist are found where they were heard last.
#[test]
fn a_song_is_looked_for_on_the_album_it_was_heard_on_last() {
    let log = [
        listen("b1", "gone", "Xb", NOW, 10.0),
        listen("b1", "b", "Xb", NOW + 60, 10.0),
    ];
    let back = looked(&log, NOW, NOW + HOUR_S);
    assert_eq!((back.songs.len(), back.artists[0].id.as_str()), (1, "Xb"));
}

/// A library built anew knows none of the old ids: that must not cost a request for each.
#[test]
fn many_gone_albums_are_not_all_asked() {
    let log: Vec<Listen> = (0..3000)
        .map(|i| listen(&format!("s{i}"), &format!("g{i}"), "Ada", NOW, 100.0))
        .collect();
    let asked = RefCell::new(0);
    let back = resolve(tally(&log, NOW, NOW + HOUR_S, None), 10, |_| {
        *asked.borrow_mut() += 1;
        Err(Error::NotFound)
    })
    .unwrap();
    assert_eq!((back.songs.len(), back.song_count), (0, 3000));
    assert!(*asked.borrow() <= 100, "{} asked", asked.borrow());
}

/// "On this day": albums only, each asked once; one that fails takes no year with it.
#[test]
fn days_name_their_albums_past_a_failing_one() {
    let log = [
        listen("bad1", "bad", "Xbad", NOW, 100.0),
        listen("a1", "a", "Xa", NOW + 1, 50.0),
        listen("a1", "a", "Xa", NOW + HOUR_S, 50.0),
    ];
    let spans = [(NOW, NOW + HOUR_S), (NOW + HOUR_S, NOW + 2 * HOUR_S)];
    let tallies = || spans.map(|(from, to)| tally(&log, from, to, None)).into();
    let asked = RefCell::new(Vec::new());
    let fetch = |id: &str| {
        asked.borrow_mut().push(id.to_string());
        match id {
            "bad" => Err(Error::Navidrome("timed out".into())),
            _ => albums(id),
        }
    };

    let days = resolve_albums(tallies(), 3, fetch).unwrap();

    assert_eq!(asked.take(), ["bad", "a"]);
    let named: Vec<usize> = days.iter().map(|day| day.albums.len()).collect();
    assert_eq!(named, [1, 1]);
    assert!(
        days.iter()
            .all(|day| day.songs.is_empty() && day.artists.is_empty())
    );

    // Nothing came at all: that is a failure, and asked again later.
    let none = resolve_albums(tallies(), 3, |_| Err(Error::Navidrome("down".into())));
    assert!(none.is_err());
}

/// A server that is gone is not waited for once per album: three failures in a row end it, as
/// a failure. One that answers "not there" answers.
#[test]
fn days_stop_asking_a_server_that_fails() {
    let ids = ["a", "b", "c", "d", "e", "f"];
    let log: Vec<Listen> = ids
        .iter()
        .zip(1..)
        .map(|(id, n)| listen(id, id, id, NOW, f64::from(100 - n)))
        .collect();
    type Answer = fn(&str) -> Result<(Album, Vec<Song>), Error>;
    let asked = |answer: Answer| {
        let asked = RefCell::new(Vec::new());
        let fetch = |id: &str| {
            asked.borrow_mut().push(id.to_string());
            answer(id)
        };
        let days = resolve_albums(vec![tally(&log, NOW, NOW + HOUR_S, None)], 6, fetch);
        (asked.take(), days.is_ok())
    };
    // One came before the server went.
    let (tried, ok) = asked(|id| match id {
        "a" => albums(id),
        _ => Err(Error::Navidrome("down".into())),
    });
    assert_eq!((tried.len(), ok), (4, false), "{tried:?}");

    let (tried, ok) = asked(|id| match id {
        "c" => Err(Error::NotFound),
        "f" => albums(id),
        _ => Err(Error::Navidrome("down".into())),
    });
    assert_eq!((tried.len(), ok), (6, true), "{tried:?}");
}

/// The server's plays klang lacks, as long as their songs; a gone song is left out.
#[test]
fn merged_adds_the_servers_plays() {
    let song = Song {
        id: "a1".into(),
        album_id: "a".into(),
        artist: "Xa".into(),
        duration_s: 200,
        ..Song::default()
    };
    let songs = HashMap::from([("a1".to_string(), song)]);
    let plays = [("a1", NOW), ("gone", NOW)].map(|(id, at)| Scrobbled {
        song_id: id.into(),
        at,
    });
    let own = listen("b1", "b", "Xb", NOW + 5, 30.0);

    let all = merged(vec![own.clone()], &[&plays[0], &plays[1]], &songs);

    let server = Listen {
        year: 1970 + 57,
        ..listen("a1", "a", "Xa", NOW, 200.0)
    };
    assert_eq!(all, [own, server]);
}

/// The server's oldest play covers the span before, though the log given does not.
#[test]
fn an_older_play_elsewhere_lets_the_span_before_count() {
    let log = [listen("a1", "a", "Xa", NOW, 40.0)];
    let back = |older| tally(&log, NOW, NOW + HOUR_S, older);

    assert_eq!(back(None).before, None);
    let older = back(Some(NOW - 5 * HOUR_S));
    assert_eq!(
        (older.before, older.first),
        (Some(0.0), Some(NOW - 5 * HOUR_S))
    );
}
