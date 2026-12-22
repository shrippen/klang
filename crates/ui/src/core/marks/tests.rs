use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use klang_player::KeyStore;

use super::super::{Brought, Origin};
use super::*;
use crate::views::ArtistPage;

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const ID: &str = "a-song";

struct Bench {
    marks: Marks,
    library: Library,
    answers: Receiver<Arrived>,
    dir: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let dir = std::env::temp_dir().join(format!("klang-marks-{name}-{}", std::process::id()));
        let (results, answers) = channel();
        Bench {
            marks: Marks::new(results),
            library: Library::demo(Path::new(WORLD), &dir).unwrap(),
            answers,
            dir,
        }
    }

    fn set(&mut self, mark: Mark) {
        self.marks
            .set(self.library.clone(), Markable::Song, ID, mark);
    }

    /// The worker's next answer, as if the server had said `answer`.
    fn answered(&mut self, answer: Result<(), &str>, last: i32) -> Option<Update> {
        let Ok(Arrived::Marked(mut done)) = self.answers.recv() else {
            panic!("no answer");
        };
        done.answer = answer.map_err(str::to_string);
        self.marks.done(done, last)
    }

    fn shown(&self) -> Value {
        self.marks.json()[ID].clone()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn said(starred: bool, rating: u8) -> Said {
    Said {
        id: ID.into(),
        starred,
        rating,
    }
}

#[test]
fn a_mark_shows_at_once_and_stays_when_the_server_took_it() {
    let mut bench = Bench::new("ok");
    bench.set(Mark::Starred);
    bench.set(Mark::Rated(4));
    assert_eq!(bench.shown(), json!({"starred": true, "rating": 4}));
    assert!(bench.answered(Ok(()), 1).is_none());
    assert!(bench.answered(Ok(()), 1).is_none());
    assert_eq!(bench.shown(), json!({"starred": true, "rating": 4}));
}

/// Refused: the last mark the server took is shown again, and the person is told.
#[test]
fn a_refused_mark_is_taken_back() {
    let mut bench = Bench::new("refused");
    bench.set(Mark::Rated(2));
    bench.answered(Ok(()), 1);
    bench.set(Mark::Rated(5));
    let trouble = bench.answered(Err("no way"), 1);
    assert!(matches!(trouble, Some(Update::Trouble(why)) if why == "no way"));
    assert_eq!(bench.shown(), json!({"rating": 2}));

    // Nothing known before: as the page has it.
    bench.set(Mark::Starred);
    bench.answered(Err("no way"), 1);
    assert_eq!(bench.shown(), json!({"rating": 2}));
}

/// Two taps in a row: the answer to the first does not bring its star back.
#[test]
fn an_answer_does_not_undo_a_later_mark() {
    let mut bench = Bench::new("later");
    bench.set(Mark::Starred);
    bench.set(Mark::Unstarred);
    bench.answered(Ok(()), 1);
    assert_eq!(bench.shown(), json!({"starred": false}));
    bench.answered(Ok(()), 1);
    assert_eq!(bench.shown(), json!({"starred": false}));
}

/// A load asked for before the mark was settled may not know of it; a later one does, and
/// may know better (another program).
#[test]
fn only_a_load_asked_for_later_counts() {
    let mut bench = Bench::new("loads");
    bench.set(Mark::Starred);
    bench.marks.heard(8, &said(false, 0));
    assert_eq!(bench.shown(), json!({"starred": true}), "still on its way");
    bench.answered(Ok(()), 8);
    bench.marks.heard(8, &said(false, 0));
    assert_eq!(bench.shown(), json!({"starred": true}), "asked for before");
    bench.marks.heard(9, &said(false, 0));
    assert_eq!(bench.shown(), json!({"starred": false}));
}

/// The queue's copy of the song that plays may be old.
#[test]
fn the_song_playing_brings_its_marks() {
    let mut bench = Bench::new("playing");
    let song = Song {
        id: ID.into(),
        rating: 3,
        ..Song::default()
    };
    bench.marks.playing(1, &song);
    assert_eq!(bench.shown(), json!({"starred": false, "rating": 3}));
    assert!(bench.marks.take_update().is_some());
    assert!(bench.marks.take_update().is_none(), "told twice");
}

#[test]
fn a_new_start_forgets_the_marks_and_late_answers() {
    let mut bench = Bench::new("start");
    bench.set(Mark::Starred);
    bench.marks.reset();
    assert!(bench.answered(Err("old server"), 1).is_none());
    assert_eq!(bench.marks.json(), json!({}));
}

/// An artist's page, or a search, corrects a mark like a song's.
#[test]
fn a_loaded_artist_corrects_its_mark() {
    let mut bench = Bench::new("artist");
    bench.set(Mark::Starred);
    bench.answered(Ok(()), 1);
    let artist = Artist {
        id: ID.into(),
        ..Artist::default()
    };
    let page = ArtistPage {
        artist,
        ..ArtistPage::default()
    };
    bench.marks.loaded(2, &Brought::artist(page).said);
    assert_eq!(bench.shown(), json!({"starred": false}));
}

/// A mark lands on the album or the artist it names, not on a song.
#[test]
fn an_album_and_an_artist_take_a_heart() {
    let dir = std::env::temp_dir().join(format!("klang-mark-what-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.connect();
    let library = core.library().unwrap();
    let album = library.random(1).unwrap().remove(0).album_id;
    let artist = library.album(&album).unwrap().0.artist_id;

    core.mark(What::Album, &album, Mark::Starred);
    core.mark(What::Artist, &artist, Mark::Starred);
    let hearts = || {
        let album = library.album(&album).unwrap().0.starred;
        (album, library.artist(&artist).unwrap().0.starred)
    };
    let start = Instant::now();
    while hearts() != (true, true) && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let marked = hearts();
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(marked, (true, true));
}
