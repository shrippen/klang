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

/// A bundle that fails takes only its own songs with it.
#[test]
fn a_bundle_that_fails_leaves_the_rest_of_the_history() {
    let [a, b] = two_songs();
    // `a` fills the first bundle but for what follows; `lost` comes in another one.
    let mut ids = vec![a.clone(), b];
    ids.extend((0..300).map(|n| format!("song-{n}")));
    let past = Past {
        lost: vec!["song-0".into()],
        ..counted(&ids)
    };
    let heard = heard(&diary_of(past, &|| true).unwrap());
    assert!(!heard.is_empty() && heard.len() < 3, "{heard:?}");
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
