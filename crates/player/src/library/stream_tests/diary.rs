//! The history day by day over a held source: the server's plays, the states in which it has
//! none to tell, and a page nobody waits for.

use super::*;
use crate::diary::{Diary, NoHistory};
use crate::history::{self, Listen};

/// Noon of the day the diary's tests play, Unix seconds.
const NOON: i64 = 20_000 * 86_400 + 43_200;

/// The library over the demo as a source that says `past` of its history, and the diary of
/// that day.
fn diary_of(past: Past, wanted: &(dyn Fn() -> bool + Sync)) -> Result<Diary, String> {
    let dir = tempfile::tempdir().unwrap();
    let history = dir.path().join("history.yaml");
    // klang heard a song the server did not count.
    let own = Source::random(&Demo::load(Path::new(WORLD)).unwrap(), 1).unwrap();
    history::append(&history, Listen::of(&own[0], 100.0, 2026, NOON));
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
    // As the service does in the background: nothing to do for a source without an owner.
    library.names.renew(library.source().unwrap(), &|| true);

    library.diary(&[(NOON - 43_200, NOON + 43_200)], wanted)
}

/// Two songs of the demo.
fn two_songs() -> [String; 2] {
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let mut songs = Source::random(&demo, 2).unwrap().into_iter();
    [(); 2].map(|()| songs.next().unwrap().id)
}

fn play(id: &str, at: i64) -> Scrobbled {
    Scrobbled {
        song_id: id.to_string(),
        at,
    }
}

/// A server that counted `ids`, one a minute.
fn counted(ids: &[String]) -> Past {
    Past {
        plays: (0..)
            .zip(ids)
            .map(|(n, id)| play(id, NOON + n * 60))
            .collect(),
        ..Past::default()
    }
}

fn heard(diary: &Diary) -> Vec<String> {
    let runs = diary.days.iter().flat_map(|day| &day.runs);
    let songs = runs.flat_map(|run| &run.songs);
    let mut ids: Vec<String> = songs.map(|one| one.song.id.clone()).collect();
    ids.sort();
    ids
}

/// Exactly the server's plays: a song twice, none of what only klang's log has.
#[test]
fn the_list_is_the_servers_answer() {
    let [a, b] = two_songs();
    let diary = diary_of(counted(&[a.clone(), a.clone(), b.clone()]), &|| true).unwrap();

    let mut all = vec![a.clone(), a, b];
    all.sort();
    assert_eq!(heard(&diary), all);
    assert_eq!(diary.missing, None);
}

/// Two songs of the demo and `made_up` the server no longer has. The ids are asked sorted,
/// so the demo's come first and `song-…` after them, a hundred in a bundle.
fn with_made_up(made_up: usize) -> (Vec<String>, [String; 2]) {
    let [a, b] = two_songs();
    let mut ids = vec![a.clone(), b.clone()];
    ids.extend((0..made_up).map(|n| format!("song-{n:03}")));
    (ids, [a, b])
}

/// A bundle that fails takes its own songs with it, and the diary says how many.
#[test]
fn a_bundle_that_fails_is_counted() {
    let (ids, mut known) = with_made_up(148);
    // In the second bundle: the last 50 of 150.
    let past = Past {
        lost: vec!["song-147".into()],
        ..counted(&ids)
    };
    let diary = diary_of(past, &|| true).unwrap();

    known.sort();
    assert_eq!(heard(&diary), known);
    assert_eq!((diary.unread, diary.gone), (50, 98));
}

#[test]
fn songs_the_server_no_longer_has_are_counted() {
    let (ids, _) = with_made_up(3);
    let diary = diary_of(counted(&ids), &|| true).unwrap();
    assert_eq!((diary.unread, diary.gone), (0, 3));

    // All of them: no day, but not "nothing was heard".
    let diary = diary_of(counted(&ids[2..]), &|| true).unwrap();
    assert_eq!((diary.days.len(), diary.gone), (0, 3));
}

/// A 404 from a server that is new enough: the way is closed, the server is not old.
#[test]
fn a_new_server_with_no_history_address_is_not_too_old() {
    let past = Past {
        silent: Some(Error::NotFound),
        version: Some("0.64.0 (abc)".into()),
        ..Past::default()
    };
    let why = diary_of(past, &|| true).unwrap_err();
    assert!(why.contains("/api"), "{why}");
}

/// A build of one's own names no release: old or closed, both are said.
#[test]
fn an_unreadable_version_names_both_reasons() {
    let past = Past {
        silent: Some(Error::NotFound),
        version: Some("dev (abc)".into()),
        ..Past::default()
    };
    let why = diary_of(past, &|| true).unwrap_err();
    assert!(why.contains("0.64") && why.contains("/api"), "{why}");
}

/// Before 0.64 and over http without a yes: a state of its own each, and nothing of klang's
/// log in its place.
#[test]
fn a_server_that_cannot_tell_says_why() {
    let why = |past| {
        let diary = diary_of(past, &|| true).unwrap();
        assert!(diary.days.is_empty());
        diary.missing
    };
    let old = Past {
        silent: Some(Error::NotFound),
        version: Some("0.63.2 (abc)".into()),
        ..Past::default()
    };
    assert_eq!(why(old), Some(NoHistory::TooOld));

    let plain = Past {
        plain: Some("http://navi.lan".into()),
        // Nothing is asked without the yes.
        silent: Some(Error::NotFound),
        ..Past::default()
    };
    let address = "http://navi.lan".into();
    assert_eq!(why(plain), Some(NoHistory::Plain(address)));
}

#[test]
fn a_server_that_does_not_answer_fails_the_load() {
    let away = Error::Navidrome("away".into());
    let told = away.to_string();
    let past = Past {
        silent: Some(away),
        ..Past::default()
    };
    assert_eq!(diary_of(past, &|| true), Err(told));
}

/// None counted, or its history switched off: empty, with no state besides.
#[test]
fn a_server_without_plays_gives_an_empty_history() {
    assert_eq!(diary_of(Past::default(), &|| true), Ok(Diary::default()));
}

/// The page was left or asked for anew: nothing more is asked for the old one.
#[test]
fn what_nobody_waits_for_is_not_asked() {
    let [a, b] = two_songs();
    let asked = Arc::new(AtomicUsize::new(0));
    let past = Past {
        asked: asked.clone(),
        ..counted(&[a, b])
    };
    diary_of(past, &|| false).unwrap();
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

/// Someone who listens a lot: the songs are asked in bundles, not one by one.
#[test]
fn a_thousand_songs_take_a_dozen_asks() {
    let ids: Vec<String> = (0..1000).map(|n| format!("song-{n}")).collect();
    let asked = Arc::new(AtomicUsize::new(0));
    let past = Past {
        asked: asked.clone(),
        plays: (0..).zip(&ids).map(|(n, id)| play(id, NOON + n)).collect(),
        ..Past::default()
    };
    diary_of(past, &|| true).unwrap();
    let asked = asked.load(Ordering::SeqCst);
    assert!((1..=15).contains(&asked), "{asked} asks");
}

/// What the list of names already holds is not asked for again.
#[test]
fn a_known_song_is_not_asked() {
    let [a, b] = two_songs();
    let asked = Arc::new(AtomicUsize::new(0));
    let past = Past {
        asked: asked.clone(),
        owner: Some("ada".into()),
        ..counted(&[a.clone(), b.clone()])
    };

    let mut all = vec![a, b];
    all.sort();
    assert_eq!(heard(&diary_of(past, &|| true).unwrap()), all);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}
