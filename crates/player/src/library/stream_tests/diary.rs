//! The history day by day over a held source: a song it fails to give, a server that does not
//! tell its plays, and a page nobody waits for.

use super::*;
use crate::diary::{Diary, OnlyKlang};
use crate::history::{self, Listen};

/// The demo as a source that says `past` of its history and holds no download back.
fn held(past: Past) -> Arc<dyn Source> {
    Arc::new(Held {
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
    })
}

/// Noon of the day the diary's tests log, Unix seconds.
const NOON: i64 = 20_000 * 86_400 + 43_200;

/// The diary of a library over `past`, its log two songs: one of an album logged with it, and
/// one logged without, which is asked for by itself. Their ids with it.
fn diary_of(past: Past) -> (Diary, [String; 2]) {
    diary_while(past, &|| true)
}

fn diary_while(past: Past, wanted: &(dyn Fn() -> bool + Sync)) -> (Diary, [String; 2]) {
    let dir = tempfile::tempdir().unwrap();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let albums = Source::albums(&demo, AlbumOrder::AlphabeticalByName, 2, 0).unwrap();
    let first = |at: usize| Source::album(&demo, &albums[at].id).unwrap().1.remove(0);
    let songs = [first(0), first(1)];
    let history = dir.path().join("history.yaml");
    for (song, album) in [(&songs[0], songs[0].album_id.as_str()), (&songs[1], "")] {
        let mut listen = Listen::of(song, f64::from(song.duration_s), 2026, NOON);
        listen.album_id = album.to_string();
        history::append(&history, listen);
    }
    let library = Library::with(Ok(held(past)), dir.path(), u64::MAX, history).unwrap();
    let spans = [(NOON - 43_200, NOON + 43_200)];

    (
        library.diary(&spans, wanted).unwrap(),
        songs.map(|song| song.id),
    )
}

fn heard(diary: &Diary) -> Vec<String> {
    let runs = diary.days.iter().flat_map(|day| &day.runs);
    let songs = runs.flat_map(|run| &run.songs);
    let mut ids: Vec<String> = songs.map(|one| one.song.id.clone()).collect();
    ids.sort();
    ids
}

#[test]
fn a_song_that_fails_leaves_the_rest_of_the_history() {
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let albums = Source::albums(&demo, AlbumOrder::AlphabeticalByName, 2, 0).unwrap();
    let lost = Source::album(&demo, &albums[1].id).unwrap().1.remove(0).id;
    let (diary, [kept, _]) = diary_of(Past {
        lost: vec![lost],
        ..Past::default()
    });
    assert_eq!(heard(&diary), [kept]);
}

#[test]
fn a_server_that_does_not_tell_its_plays_says_why() {
    let why = |past| diary_of(past).0.only_klang;
    let silent = |error| Past {
        silent: Some(error),
        ..Past::default()
    };

    assert_eq!(why(Past::default()), None);
    assert_eq!(why(silent(Error::NotFound)), Some(OnlyKlang::TooOld));
    let away = Error::Navidrome("away".into());
    let told = away.to_string();
    assert_eq!(why(silent(away)), Some(OnlyKlang::Failed(told)));
    let plain = Past {
        plain: Some("http://navi.lan".into()),
        // Nothing is asked without the yes.
        silent: Some(Error::NotFound),
        ..Past::default()
    };
    assert_eq!(why(plain), Some(OnlyKlang::Plain("http://navi.lan".into())));
}

/// The page was left or asked for anew: nothing more is asked for the old one.
#[test]
fn what_nobody_waits_for_is_not_asked() {
    let asked = Arc::new(AtomicUsize::new(0));
    let past = Past {
        asked: asked.clone(),
        ..Past::default()
    };
    diary_while(past, &|| false);
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

/// Quit at 60 %, another song put on after the restart, then the first taken up: one hearing,
/// where it was finished.
#[test]
fn a_song_quit_and_taken_up_again_is_one_hearing() {
    let dir = tempfile::tempdir().unwrap();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let mut songs = Source::random(&demo, 2).unwrap();
    let (b, a) = (songs.remove(1), songs.remove(0));
    let history = dir.path().join("history.yaml");
    let queue = dir.path().join("queue.yaml");
    let length = f64::from(a.duration_s);
    let open = || {
        let source = held(Past::default());
        let library = Library::with(Ok(source), dir.path(), u64::MAX, history.clone()).unwrap();
        let mut settings = Settings::default();
        settings.output.device = Some(SILENT.to_string());
        let player = Player::with_library(
            SettingsCell::new(settings),
            library,
            dir.path().to_path_buf(),
        )
        .unwrap();
        player.keep_queue(queue.clone());
        player
    };
    let plays = |player: &Player, song: &Song, from: f64| {
        until(player, |status| {
            let sounds = status.song.as_ref().is_some_and(|one| one.id == song.id);
            sounds && status.position_s > from
        })
    };

    let player = open();
    player.put_on(vec![a.clone()], 0, Box::new(Silence), Guests::Never);
    assert!(plays(&player, &a, MOVED_S), "it never began");
    player.seek(length * 0.6);
    assert!(plays(&player, &a, length * 0.6), "it did not go on");
    drop(player);

    let player = open();
    player.put_on(vec![b.clone()], 0, Box::new(Silence), Guests::Never);
    assert!(plays(&player, &b, MOVED_S), "the other never began");
    assert!(until(&player, |status| !status.begun.is_empty()));
    let left = player.status().begun[0].id;
    player.take_up(left, Box::new(Silence));
    assert!(
        plays(&player, &a, length * 0.6 + MOVED_S),
        "it was not taken up"
    );
    drop(player);

    let log = history::read(&history).unwrap();
    let parts: Vec<&Listen> = log
        .iter()
        .filter(|listen| listen.song_id.as_ref() == Some(&a.id))
        .collect();
    assert_eq!(parts.len(), 2, "{log:?}");
    // Not the demo itself: it would tell its made-up days instead of the log.
    let source = held(Past::default());
    let library = Library::with(Ok(source), dir.path(), u64::MAX, history.clone()).unwrap();
    let diary = library.diary(&[(0, i64::MAX / 2)], &|| true).unwrap();
    let shown: Vec<i64> = diary
        .days
        .iter()
        .flat_map(|day| &day.runs)
        .flat_map(|run| &run.songs)
        .filter(|one| one.song.id == a.id)
        .map(|one| one.at)
        .collect();
    assert_eq!(shown, [parts[1].at.unwrap()], "{log:?}");
    assert!(parts[1].resumed && !parts[0].resumed, "{log:?}");
}
