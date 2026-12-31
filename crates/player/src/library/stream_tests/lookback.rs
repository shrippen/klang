//! "Looking back" over a held source: the server's plays beside klang's own log.

use super::*;
use crate::history::{self, Listen};
use crate::lookback::{HeardBy, LookBack};

/// A round day start, Unix seconds.
const DAY: i64 = 20_000 * 86_400;
const DAY_S: i64 = 86_400;
const NOON: i64 = DAY + DAY_S / 2;

/// A library over a source that says `past` of its history, with `log` as klang's own.
fn library_of(past: Past, log: &[Listen]) -> (tempfile::TempDir, Library) {
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.yaml");
    for listen in log {
        history::append(&history, listen.clone());
    }
    let held = Held {
        demo: Demo::load(Path::new(WORLD)).unwrap(),
        half: crossbeam_channel::unbounded().0,
        release: crossbeam_channel::unbounded().1,
        aborts: false,
        downloads: Arc::default(),
        company_takes: Duration::ZERO,
        asked: Arc::default(),
        broken: Vec::new(),
        scored: Arc::default(),
        past,
    };
    let library = Library::with(Ok(Arc::new(held)), dir.path(), u64::MAX, history).unwrap();
    (dir, library)
}

fn two_songs() -> [Song; 2] {
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let mut songs = Source::random(&demo, 2).unwrap().into_iter();
    [(); 2].map(|()| songs.next().unwrap())
}

fn play(song: &Song, at: i64) -> Scrobbled {
    Scrobbled {
        song_id: song.id.clone(),
        at,
    }
}

/// klang heard `seconds` of `song` from `at` on.
fn logged(song: &Song, at: i64, seconds: f64) -> Listen {
    Listen {
        at: Some(at),
        ..Listen::of(song, seconds, 2026, 0)
    }
}

fn counted(plays: Vec<Scrobbled>) -> Past {
    Past {
        plays,
        ..Past::default()
    }
}

fn back(library: &Library, from: i64, to: i64) -> LookBack {
    library.look_back(from, to, 10, &|| true).unwrap()
}

fn seconds(back: &LookBack) -> f64 {
    back.hours.iter().map(|hour| hour.seconds).sum()
}

/// (song id, plays), by id.
fn songs(back: &LookBack) -> Vec<(String, u32)> {
    let mut songs: Vec<(String, u32)> = back
        .songs
        .iter()
        .map(|heard| (heard.song.id.clone(), heard.plays))
        .collect();
    songs.sort();
    songs
}

fn by_id(mut songs: Vec<(String, u32)>) -> Vec<(String, u32)> {
    songs.sort();
    songs
}

#[test]
fn what_other_apps_played_is_shown() {
    let [a, b] = two_songs();
    let past = counted(vec![
        play(&a, NOON),
        play(&a, NOON + 900),
        play(&b, NOON + 1800),
    ]);
    let (_dir, library) = library_of(past, &[]);

    let back = back(&library, DAY, DAY + DAY_S);

    let all = vec![(a.id.clone(), 2), (b.id.clone(), 1)];
    assert_eq!(songs(&back), by_id(all));
    let length = 2 * a.duration_s + b.duration_s;
    assert_eq!(seconds(&back), f64::from(length));
    assert_eq!(back.first, Some(NOON));
    assert_eq!(back.by, HeardBy::Navidrome);
}

/// klang's own play, which the server counted as it ended, is one play with klang's seconds;
/// one klang alone has counts beside the server's.
#[test]
fn a_play_both_know_counts_once() {
    let [a, b] = two_songs();
    let past = counted(vec![play(&a, NOON + 100), play(&b, NOON + 5000)]);
    let log = [logged(&a, NOON, 100.0), logged(&a, NOON + 9000, 20.0)];
    let (_dir, library) = library_of(past, &log);

    let back = back(&library, DAY, DAY + DAY_S);

    let all = vec![(a.id.clone(), 2), (b.id.clone(), 1)];
    assert_eq!(songs(&back), by_id(all));
    assert_eq!(seconds(&back), 120.0 + f64::from(b.duration_s));
}

/// A play over midnight belongs to the day it began, by klang's log: the server's later time
/// must not count it into the next day too.
#[test]
fn a_play_over_the_days_end_counts_in_one_day() {
    let [a, b] = two_songs();
    let past = counted(vec![
        play(&a, DAY + DAY_S + 40),
        play(&b, DAY + DAY_S + 3000),
    ]);
    let log = [logged(&a, DAY + DAY_S - 60, 100.0)];
    let (_dir, library) = library_of(past, &log);

    let first = back(&library, DAY, DAY + DAY_S);
    let next = back(&library, DAY + DAY_S, DAY + 2 * DAY_S);

    assert_eq!(songs(&first), [(a.id.clone(), 1)]);
    assert_eq!(songs(&next), [(b.id.clone(), 1)]);
}

/// From `from` on and before `to`, also over an hour's and a day's edge.
#[test]
fn the_spans_edges_are_the_callers() {
    let [a, b] = two_songs();
    let past = counted(vec![play(&a, DAY), play(&b, DAY + DAY_S)]);
    let (_dir, library) = library_of(past, &[]);

    assert_eq!(
        songs(&back(&library, DAY, DAY + DAY_S)),
        [(a.id.clone(), 1)]
    );
    let next = back(&library, DAY + DAY_S, DAY + 2 * DAY_S);
    assert_eq!(songs(&next), [(b.id.clone(), 1)]);
    assert_eq!(next.before, Some(f64::from(a.duration_s)));
}

/// A server that cannot tell: klang's log, as ever.
#[test]
fn without_the_servers_list_klangs_log_counts() {
    let [a, b] = two_songs();
    let log = [logged(&b, NOON, 50.0)];
    let plays = vec![play(&a, NOON)];
    let pasts = [
        Past {
            silent: Some(Error::NotFound),
            version: Some("0.63.2 (abc)".into()),
            ..counted(plays.clone())
        },
        Past {
            silent: Some(Error::NotFound),
            version: Some("0.64.0 (abc)".into()),
            ..counted(plays.clone())
        },
        Past {
            silent: Some(Error::Navidrome("away".into())),
            ..counted(plays.clone())
        },
        Past {
            plain: Some("http://navi.lan".into()),
            ..counted(plays)
        },
        Past::default(),
    ];

    let why = [
        HeardBy::TooOld,
        HeardBy::Unread,
        HeardBy::Unread,
        HeardBy::Plain,
        HeardBy::Empty,
    ];

    for (past, why) in pasts.into_iter().zip(why) {
        let (_dir, library) = library_of(past, &log);
        let back = back(&library, DAY, DAY + DAY_S);
        assert_eq!(songs(&back), [(b.id.clone(), 1)]);
        assert_eq!(seconds(&back), 50.0);
        assert_eq!(back.by, why);
    }
}

#[test]
fn on_this_day_names_what_other_apps_played() {
    let [a, _] = two_songs();
    let past = counted(vec![play(&a, NOON)]);
    let (_dir, library) = library_of(past, &[]);

    let days = library
        .on_days(&[(DAY, DAY + DAY_S), (DAY - DAY_S, DAY)], 3, &|| true)
        .unwrap();

    assert_eq!(days.len(), 1);
    assert_eq!(days[0].albums[0].album.id, a.album_id);
}

/// A play counted after the first look, however old its time, is there at the next; so is
/// a span further back than any asked before. Only that is asked for.
#[test]
fn only_what_is_new_is_asked_again() {
    let [a, b] = two_songs();
    let month = 30 * DAY_S;
    let plays = Arc::new(Mutex::new(vec![play(&a, DAY - month), play(&a, NOON)]));
    let past = Past {
        more: plays.clone(),
        ..Past::default()
    };
    let asked = past.pages.clone();
    let (_dir, library) = library_of(past, &[]);
    assert_eq!(
        songs(&back(&library, DAY, DAY + DAY_S)),
        [(a.id.clone(), 1)]
    );
    let first = std::mem::take(&mut *asked.lock().unwrap());
    assert_eq!(first.len(), 1, "{first:?}");
    let from = first[0].0;

    // Told late: an old time, the newest row.
    plays.lock().unwrap().push(play(&b, NOON - 60));
    let all = vec![(a.id.clone(), 1), (b.id.clone(), 1)];
    assert_eq!(songs(&back(&library, DAY, DAY + DAY_S)), by_id(all));
    assert_eq!(std::mem::take(&mut *asked.lock().unwrap()), [(from, 0)]);

    let whole = back(&library, 0, DAY + DAY_S);
    assert_eq!(seconds(&whole), f64::from(2 * a.duration_s + b.duration_s));
    let further = std::mem::take(&mut *asked.lock().unwrap());
    assert_eq!(further, [(from, 1), (0, 0)]);
}

/// A play deleted moves the rows: the list is read anew.
#[test]
fn a_deleted_play_is_gone_at_the_next_look() {
    let [a, b] = two_songs();
    let plays = Arc::new(Mutex::new(vec![play(&a, NOON), play(&b, NOON + 60)]));
    let past = Past {
        more: plays.clone(),
        ..Past::default()
    };
    let (_dir, library) = library_of(past, &[]);
    back(&library, DAY, DAY + DAY_S);

    plays.lock().unwrap().remove(1);

    assert_eq!(
        songs(&back(&library, DAY, DAY + DAY_S)),
        [(a.id.clone(), 1)]
    );
}

/// A span given up asks nothing more and keeps nothing half.
#[test]
fn what_nobody_waits_for_is_not_read() {
    let [a, _] = two_songs();
    let past = counted(vec![play(&a, NOON)]);
    let asked = past.pages.clone();
    let (_dir, library) = library_of(past, &[]);

    library.look_back(DAY, DAY + DAY_S, 10, &|| false).unwrap();
    asked.lock().unwrap().clear();

    assert_eq!(
        songs(&back(&library, DAY, DAY + DAY_S)),
        [(a.id.clone(), 1)]
    );
    let from = asked.lock().unwrap()[0];
    assert_eq!(from.1, 0, "read from the start");
}
