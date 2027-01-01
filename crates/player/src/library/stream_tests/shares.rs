//! Hours per year and album (`heard`, for Echolot, Bohrkern and Flur) over a held source.

use super::lookback::{DAY, NOON, counted, library_of, logged, play};
use super::*;
use crate::HeardBy;
use crate::history::{Heard, Listen};

fn heard(library: &Library) -> Vec<Heard> {
    library.heard(&[], &|| true).unwrap().rows
}

/// (album id, seconds), by id.
fn seconds(rows: &[Heard]) -> Vec<(String, f64)> {
    let mut all: Vec<(String, f64)> = rows
        .iter()
        .map(|row| {
            let seconds = (row.share.hours * 3600.0).round();
            (row.share.album_id.clone(), seconds)
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// Two songs on two albums.
fn two_albums() -> [Song; 2] {
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let songs = Source::random(&demo, 50).unwrap();
    let a = songs[0].clone();
    let b = songs.into_iter().find(|b| b.album_id != a.album_id);
    [a, b.expect("a second album")]
}

#[test]
fn what_other_apps_played_is_in_the_hours() {
    let [a, b] = two_albums();
    let past = counted(vec![
        play(&a, NOON),
        play(&a, NOON + 900),
        play(&b, NOON + 1800),
    ]);
    let (_dir, library) = library_of(past, &[]);

    let rows = heard(&library);

    let mut all = vec![
        (a.album_id.clone(), f64::from(2 * a.duration_s)),
        (b.album_id.clone(), f64::from(b.duration_s)),
    ];
    all.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(seconds(&rows), all);
    assert!(rows.iter().all(|row| row.album.is_ok()));
    // The day of the play, not of the asking.
    assert!(rows.iter().all(|row| row.share.year == 2024));
}

#[test]
fn a_play_both_know_is_in_the_hours_once() {
    let [a, _] = two_albums();
    let past = counted(vec![play(&a, NOON + 100)]);
    let log = [Listen {
        year: 2024,
        ..logged(&a, NOON, 100.0)
    }];
    let (_dir, library) = library_of(past, &log);

    assert_eq!(seconds(&heard(&library)), [(a.album_id.clone(), 100.0)]);
}

/// An entry without a time may be any play of its album that year: it is not counted twice.
#[test]
fn an_entry_without_a_time_is_not_doubled() {
    let [a, _] = two_albums();
    let past = counted(vec![play(&a, DAY), play(&a, DAY + 900)]);
    let old = Listen {
        year: 2024,
        at: None,
        song_id: None,
        ..logged(&a, 0, 30.0)
    };
    let (_dir, library) = library_of(past, &[old]);

    let both = f64::from(2 * a.duration_s);
    assert_eq!(seconds(&heard(&library)), [(a.album_id.clone(), both)]);
}

#[test]
fn without_the_servers_list_the_hours_are_klangs() {
    let [a, b] = two_albums();
    let past = Past {
        silent: Some(Error::NotFound),
        version: Some("0.63.2 (abc)".into()),
        ..counted(vec![play(&a, NOON)])
    };
    let (_dir, library) = library_of(past, &[logged(&b, NOON, 50.0)]);

    assert_eq!(seconds(&heard(&library)), [(b.album_id.clone(), 50.0)]);
}

/// Fifty thousand plays: every second counts, and it is soon done.
#[test]
fn fifty_thousand_plays_add_up() {
    let [a, b] = two_albums();
    let plays = (0..50_000)
        .map(|n| play(if n % 2 == 0 { &a } else { &b }, NOON - n * 600))
        .collect();
    let (_dir, library) = library_of(counted(plays), &[]);
    let started = Instant::now();

    let rows = heard(&library);

    let all: f64 = seconds(&rows).iter().map(|row| row.1).sum();
    assert_eq!(all, f64::from(25_000 * (a.duration_s + b.duration_s)));
    assert!(started.elapsed() < PATIENCE, "{:?}", started.elapsed());
}

/// The mode was closed: nothing more is asked, and no half answer comes.
#[test]
fn what_nobody_waits_for_is_not_loaded() {
    let [a, _] = two_albums();
    let past = counted(vec![play(&a, NOON)]);
    let asked = past.pages.clone();
    let (_dir, library) = library_of(past, &[]);

    assert!(library.heard(&[], &|| false).is_err());
    assert!(asked.lock().unwrap().is_empty());
}

/// With an empty log and no list from the server, the modes must be able to say why.
#[test]
fn the_reason_comes_with_the_history() {
    let [a, _] = two_albums();
    use klang_navidrome::Error as Nd;
    let silent = |why: Nd| Past {
        silent: Some(Error::Navidrome(why.to_string())),
        ..counted(vec![play(&a, NOON)])
    };
    let plain = Past {
        plain: Some("http://navi.lan".into()),
        ..counted(vec![play(&a, NOON)])
    };

    for (past, by) in [
        (plain, HeardBy::Plain),
        (silent(Nd::TimedOut), HeardBy::Away),
        (silent(Nd::Auth), HeardBy::Refused),
        (counted(vec![play(&a, NOON)]), HeardBy::Navidrome),
    ] {
        let (_dir, library) = library_of(past, &[]);
        assert_eq!(library.heard(&[], &|| true).unwrap().by, by);
    }
}

#[test]
fn plays_without_their_songs_are_counted_as_missing() {
    let [a, _] = two_albums();
    // The second bundle of a hundred ids fails.
    let mut plays = vec![play(&a, NOON)];
    plays.extend((0..149).map(|n| Scrobbled {
        song_id: format!("song-{n:03}"),
        at: NOON + n,
    }));
    let past = Past {
        lost: vec!["song-147".into()],
        ..counted(plays)
    };
    let (_dir, library) = library_of(past, &[]);

    assert_eq!(library.heard(&[], &|| true).unwrap().unread, 50);
}

/// New Year's night in Berlin, half past twelve: the window's year, as in "Looking back".
#[test]
fn a_year_is_the_windows() {
    const NEW_YEAR_UTC: i64 = 1_735_689_600; // 2025-01-01 00:00 UTC
    const HOUR: i64 = 3600;
    const YEAR: i64 = 365 * 24 * HOUR;
    let [a, b] = two_albums();
    let at = NEW_YEAR_UTC - HOUR / 2;
    let years = [(NEW_YEAR_UTC - HOUR, NEW_YEAR_UTC - HOUR + YEAR)];
    let log = [Listen {
        year: 2024,
        ..logged(&b, at, 60.0)
    }];
    let (_dir, library) = library_of(counted(vec![play(&a, at)]), &log);

    let rows = library.heard(&years, &|| true).unwrap().rows;

    let found: Vec<i32> = rows.iter().map(|row| row.share.year).collect();
    assert_eq!(found, [2025, 2025]);
}
