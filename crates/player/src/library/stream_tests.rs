//! A song begins while its download is held halfway, and plays on after it is released.
//!
//! ```text
//!  Held::download: writes half ─▶ progress ─▶ signals `half` ─▶ waits for `release`
//!                                                         ▲
//!  test: start(song) ─▶ sounds, position moves ───────────┘ then release, plays on
//! ```

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark, Markable,
    PlayQueue, Playlist, Rules, Scrobble, Scrobbled, SmartList, Song,
};

use super::Library;
use crate::core::{Taste, Wish};
use crate::demo::Demo;
use crate::history::YearShare;
use crate::library::Error;
use crate::source::Search;
use crate::source::{Listed, Miss, Source};
use crate::{Dj, Event, Guests, Player, Settings, SettingsCell, Silence, Start};

/// What the history day by day makes of a held source.
mod diary;
/// What "Looking back" makes of it.
mod lookback;

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(20);
/// Seconds into the song that show it really plays.
const MOVED_S: f64 = 0.5;
/// Long enough for another download of a demo song, rendered in a debug build.
const SETTLE_S: u64 = 12;

/// The demo world, but its downloads stop halfway until released; with `aborts` they
/// then break off instead of finishing.
struct Held {
    demo: Demo,
    half: Sender<()>,
    release: Receiver<()>,
    aborts: bool,
    downloads: Arc<AtomicUsize>,
    /// How long the DJ's question takes, and how many were put.
    company_takes: Duration,
    asked: Arc<AtomicUsize>,
    /// Songs whose score the server fails to give, and how many scores were asked.
    broken: Vec<String>,
    scored: Arc<AtomicUsize>,
    /// What it says of its history.
    past: Past,
}

/// What a held source says of the plays it counted, and of their songs.
#[derive(Default)]
struct Past {
    plays: Vec<Scrobbled>,
    /// Why it does not tell its plays.
    silent: Option<Error>,
    /// The address a sign-in would need a yes for.
    plain: Option<String>,
    /// Songs it fails to give, until `healed`.
    lost: Vec<String>,
    healed: Arc<std::sync::atomic::AtomicBool>,
    /// Holds each page of plays until this closes.
    gate: Option<Receiver<()>>,
    /// What its ping names as its version.
    version: Option<String>,
    /// Whose names it lists; none: it lists none.
    owner: Option<String>,
    /// How many asks for songs or albums there were.
    asked: Arc<AtomicUsize>,
    /// Plays beside `plays` that a test changes while the library runs.
    more: Arc<Mutex<Vec<Scrobbled>>>,
    /// `(from, start)` of each ask for a page of plays.
    pages: Arc<Mutex<Vec<(i64, usize)>>>,
}

impl Source for Held {
    fn download(
        &self,
        song: &Song,
        _: Delivery,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        self.downloads.fetch_add(1, Ordering::SeqCst);
        let whole = to.with_extension("whole");
        self.demo.render(song, &whole).map_err(Error::Cache)?;
        let bytes = std::fs::read(&whole).map_err(|why| Error::Cache(why.to_string()))?;
        let _ = std::fs::remove_file(&whole);

        // Written like a real download: one file, growing.
        let cache = |why: std::io::Error| Error::Cache(why.to_string());
        let mut file = File::create(to).map_err(cache)?;
        let half = bytes.len() / 2;
        file.write_all(&bytes[..half]).map_err(cache)?;
        progress(half as u64);
        let _ = self.half.send(());
        let _ = self.release.recv_timeout(PATIENCE);
        if self.aborts {
            return Err(Error::Cache("connection lost".into()));
        }

        file.write_all(&bytes[half..]).map_err(cache)?;
        progress(bytes.len() as u64);

        Ok(())
    }

    fn has_audiomuse(&self) -> bool {
        Source::has_audiomuse(&self.demo)
    }

    fn song(&self, id: &str) -> Result<Song, Error> {
        self.past.asked.fetch_add(1, Ordering::SeqCst);
        if self.past.lost.iter().any(|lost| lost == id) {
            return Err(Error::Navidrome("away".into()));
        }
        Source::song(&self.demo, id)
    }

    fn owner(&self) -> Option<String> {
        self.past.owner.clone()
    }

    fn listing(&self, size: usize, from: [usize; 3]) -> Result<Hits, crate::source::NoNames> {
        Source::listing(&self.demo, size, from)
    }

    /// One ask for them all, failing if one of them is lost.
    fn songs_by_id(&self, ids: &[&str]) -> Result<Vec<Song>, Error> {
        self.past.asked.fetch_add(1, Ordering::SeqCst);
        let healed = self.past.healed.load(Ordering::SeqCst);
        if !healed
            && self
                .past
                .lost
                .iter()
                .any(|lost| ids.contains(&lost.as_str()))
        {
            return Err(Error::Navidrome("away".into()));
        }
        let songs = ids
            .iter()
            .filter_map(|id| Source::song(&self.demo, id).ok());
        Ok(songs.collect())
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        Source::search(&self.demo, query, limit)
    }

    fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        Source::random(&self.demo, count)
    }

    fn random_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error> {
        Source::random_years(&self.demo, count, from, to)
    }

    fn starred(&self) -> Result<Vec<Song>, Error> {
        Source::starred(&self.demo)
    }

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error> {
        Source::albums(&self.demo, order, count, offset)
    }

    fn genres(&self) -> Result<Vec<Genre>, Error> {
        Source::genres(&self.demo)
    }

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        Source::album(&self.demo, id)
    }

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        Source::artist(&self.demo, id)
    }

    fn artist_info(&self, id: &str) -> Result<klang_navidrome::ArtistInfo, Error> {
        Source::artist_info(&self.demo, id)
    }

    fn album_notes(&self, id: &str) -> Result<String, Error> {
        Source::album_notes(&self.demo, id)
    }

    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        Source::top_songs(&self.demo, name, count)
    }

    fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error> {
        Source::internet_radios(&self.demo)
    }

    fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        Source::playlists(&self.demo)
    }

    fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        Source::playlist(&self.demo, id)
    }

    fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        Source::create_playlist(&self.demo, name, song_ids)
    }

    fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        Source::add_to_playlist(&self.demo, id, song_ids)
    }

    fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        Source::rename_playlist(&self.demo, id, name)
    }

    fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        Source::delete_playlist(&self.demo, id)
    }

    fn remove_from_playlist(&self, id: &str, index: usize) -> Result<(), Error> {
        Source::remove_from_playlist(&self.demo, id, index)
    }

    fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        Source::set_playlist_songs(&self.demo, id, song_ids)
    }

    fn login_needs_yes(
        &self,
        _purpose: klang_navidrome::SignInFor,
    ) -> Result<Option<String>, Error> {
        Ok(self.past.plain.clone())
    }

    fn scrobbled(&self, from: i64, to: i64) -> Result<Vec<Scrobbled>, Error> {
        match &self.past.silent {
            Some(why) => Err(why.clone()),
            None => {
                let inside = |play: &&Scrobbled| (from..to).contains(&play.at);
                let more = self.past.more.lock().unwrap();
                let all = self.past.plays.iter().chain(more.iter());
                Ok(all.filter(inside).cloned().collect())
            }
        }
    }

    fn scrobbled_since(
        &self,
        from: i64,
        to: i64,
        start: usize,
        wanted: &dyn Fn() -> bool,
    ) -> Result<Vec<Scrobbled>, Error> {
        if !wanted() {
            return Ok(Vec::new());
        }
        self.past.pages.lock().unwrap().push((from, start));
        if let Some(gate) = &self.past.gate {
            let _ = gate.recv_timeout(PATIENCE);
        }
        Ok(self.scrobbled(from, to)?.into_iter().skip(start).collect())
    }

    fn server_version(&self) -> Result<Option<String>, Error> {
        Ok(self.past.version.clone())
    }

    fn check_rules_access(&self) -> Result<(), Error> {
        Source::check_rules_access(&self.demo)
    }

    fn smart_list(&self, id: &str) -> Result<SmartList, Error> {
        Source::smart_list(&self.demo, id)
    }

    fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error> {
        Source::create_smart(&self.demo, name, rules)
    }

    fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error> {
        Source::update_smart(&self.demo, id, name, rules)
    }

    fn scrobble_at(&self, id: &str, at: i64) -> Result<(), Miss> {
        self.demo.scrobble_at(id, at)
    }

    fn counted(&self, id: &str, at: i64) -> Result<Listed, Miss> {
        self.demo.counted(id, at)
    }

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        Source::scrobble(&self.demo, id, kind)
    }

    fn play_queue(&self) -> Result<Option<PlayQueue>, Error> {
        Source::play_queue(&self.demo)
    }

    fn save_play_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error> {
        Source::save_play_queue(&self.demo, song_ids, current, position_s, device)
    }

    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        Source::mark(&self.demo, what, id, mark)
    }

    fn lyrics(&self, id: &str) -> Result<Lyrics, Error> {
        Source::lyrics(&self.demo, id)
    }

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        Source::similar(&self.demo, id, count)
    }

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        Source::describe(&self.demo, text, count)
    }

    fn company(&self, search: &Search) -> Result<Vec<Song>, Error> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(self.company_takes);
        Source::company(&self.demo, search)
    }

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        Source::path(&self.demo, from, to, steps)
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.scored.fetch_add(ids.len(), Ordering::SeqCst);
        if ids.iter().any(|id| self.broken.contains(id)) {
            return Err(Error::AudioMuse("status 500".into()));
        }
        Source::scores(&self.demo, ids)
    }

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        Source::plan(&self.demo, from, to)
    }

    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String> {
        Source::history(&self.demo, log)
    }

    fn cover(&self, id: &str, size: u32, to: &Path) -> Result<(), Error> {
        Source::cover(&self.demo, id, size, to)
    }
}

/// Polls the player until `held` is true; false after `PATIENCE`.
fn until(player: &Player, held: impl Fn(&crate::Status) -> bool) -> bool {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if held(&player.status()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// A player over a held library in its own folder; the song to play, the signal that its
/// download began, the way to release it, and how often it was downloaded.
struct Stage {
    player: Player,
    song: Song,
    half: Receiver<()>,
    release: Sender<()>,
    downloads: Arc<AtomicUsize>,
    dir: tempfile::TempDir,
}

fn stage(aborts: bool) -> Stage {
    let dir = tempfile::tempdir().unwrap();

    let (half, half_rx) = crossbeam_channel::unbounded();
    let (release_tx, release) = crossbeam_channel::unbounded();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let song = Source::random(&demo, 1).unwrap().remove(0);
    let downloads = Arc::new(AtomicUsize::new(0));
    let held = Held {
        demo,
        half,
        release,
        aborts,
        downloads: downloads.clone(),
        company_takes: Duration::ZERO,
        asked: Arc::default(),
        broken: Vec::new(),
        scored: Arc::default(),
        past: Past::default(),
    };
    let library = Library::with(
        Ok(Arc::new(held)),
        dir.path(),
        u64::MAX,
        dir.path().join("history.yaml"),
    )
    .unwrap();

    // Silent: nobody hears a test run. Without the null device the engine would fall back
    // to a real one.
    let silent = crate::devices().iter().any(|device| device.id == SILENT);
    assert!(silent, "no {SILENT} device: streams would be heard");
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    let player = Player::with_library(
        SettingsCell::new(settings),
        library,
        dir.path().to_path_buf(),
    )
    .unwrap();
    player.start(song.clone(), Some(Box::new(Silence)), Start::Cut);

    Stage {
        player,
        song,
        half: half_rx,
        release: release_tx,
        downloads,
        dir,
    }
}

#[test]
fn a_download_that_breaks_after_the_song_began_is_fetched_once_more_then_reported_once() {
    let Stage {
        dir: _dir,
        player,
        song,
        half,
        release,
        downloads,
    } = stage(true);

    // Both tries are released at once; each breaks off halfway.
    let _ = release.send(());
    let _ = release.send(());
    half.recv_timeout(PATIENCE).expect("the download began");
    let mut failures = 0;
    let count = |player: &Player| {
        player
            .events()
            .try_iter()
            .filter(|e| matches!(e, Event::Failed { .. }))
            .count()
    };
    let end = Instant::now() + PATIENCE;
    while failures == 0 && Instant::now() < end {
        failures += count(&player);
        std::thread::sleep(Duration::from_millis(50));
    }
    // Time for a wrong second report or a third download (a demo render is slow).
    std::thread::sleep(Duration::from_secs(SETTLE_S));
    failures += count(&player);
    let tries = downloads.load(Ordering::SeqCst);
    drop(player);

    assert_eq!(tries, 2, "{}: downloaded {tries} times", song.id);
    assert_eq!(failures, 1, "reported {failures} times");
}

#[test]
fn a_song_plays_while_its_download_is_held_halfway() {
    let Stage {
        dir,
        player,
        song,
        half: half_rx,
        release: release_tx,
        ..
    } = stage(false);

    half_rx.recv_timeout(PATIENCE).expect("the download began");
    let plays = until(&player, |status| {
        status.song.as_ref().is_some_and(|s| s.id == song.id) && status.position_s > MOVED_S
    });
    let heard: Vec<Event> = player.events().try_iter().collect();
    let file = dir
        .path()
        .join("audio")
        .join(format!("{}.{}", song.id, song.suffix));
    let marked = file
        .with_extension(format!("{}.loading", song.suffix))
        .exists();

    // Released: the rest arrives and the song plays on.
    let _ = release_tx.send(());
    let before = player.status().position_s;
    let on = until(&player, |status| status.position_s > before + MOVED_S);
    let failed = player
        .events()
        .try_iter()
        .any(|e| matches!(e, Event::Failed { .. }));
    let marker_left = file
        .with_extension(format!("{}.loading", song.suffix))
        .exists();
    drop(player);

    assert!(plays, "the song did not begin while its download was held");
    assert!(
        heard
            .iter()
            .any(|e| matches!(e, Event::Playing(s) if s.id == song.id))
    );
    assert!(marked, "no marker while the file was written");
    assert!(on, "the song stopped when the download finished");
    assert!(!failed, "the song failed");
    assert!(!marker_left, "the marker stayed");
}

/// Every question for a guest takes long; skipping goes on all the same, and only one is
/// put at a time.
#[test]
fn a_server_slow_about_guests_holds_nothing_up() {
    const SKIPS: usize = 7;
    const PROMPT: Duration = Duration::from_secs(5);

    let dir = tempfile::tempdir().unwrap();
    let (half, _half) = crossbeam_channel::unbounded();
    // Nobody holds the other end: downloads are not held.
    let (_, release) = crossbeam_channel::unbounded();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let mut songs = Source::random(&demo, 40).unwrap();
    // One per album: none that joins another.
    let mut albums = std::collections::HashSet::new();
    songs.retain(|song| albums.insert(song.album_id.clone()));
    songs.truncate(SKIPS + 2);
    let asked = Arc::new(AtomicUsize::new(0));
    let slow = Held {
        demo,
        half,
        release,
        aborts: false,
        downloads: Arc::default(),
        company_takes: Duration::from_secs(60),
        asked: asked.clone(),
        broken: Vec::new(),
        scored: Arc::default(),
        past: Past::default(),
    };
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(slow)), dir.path(), u64::MAX, history).unwrap();
    for song in &songs {
        library.fetch(song).unwrap();
    }
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.dj = Dj::Often;
    let cache = dir.path().to_path_buf();
    let player = Player::with_library(SettingsCell::new(settings), library, cache).unwrap();

    player.put_on(songs.clone(), 0, Box::new(Silence), Guests::Welcome);
    let playing = |song: &Song| {
        let id = song.id.clone();
        move |status: &crate::Status| status.song.as_ref().is_some_and(|now| now.id == id)
    };
    assert!(until(&player, playing(&songs[0])));
    for song in &songs[1..=SKIPS] {
        let skipped = Instant::now();
        player.skip();
        assert!(until(&player, playing(song)));
        assert!(skipped.elapsed() < PROMPT, "{:?}", skipped.elapsed());
    }
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn no_question_for_a_guest_between_two_songs_of_an_album() {
    let dir = tempfile::tempdir().unwrap();
    let (half, _half) = crossbeam_channel::unbounded();
    let (_, release) = crossbeam_channel::unbounded();
    let asked = Arc::new(AtomicUsize::new(0));
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let album = Source::random(&demo, 1).unwrap().remove(0).album_id;
    let mut songs = Source::album(&demo, &album).unwrap().1;
    // As a library without track numbers gives them.
    songs.iter_mut().for_each(|song| song.track = None);
    let held = Held {
        demo,
        half,
        release,
        aborts: false,
        downloads: Arc::default(),
        company_takes: Duration::ZERO,
        asked: asked.clone(),
        broken: Vec::new(),
        scored: Arc::default(),
        past: Past::default(),
    };
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(held)), dir.path(), u64::MAX, history).unwrap();
    let ask = |after: &Song| {
        let wish = Wish {
            mode: Default::default(),
            like: songs[0].clone(),
            after: after.clone(),
            taste: Taste::default(),
        };
        library
            .company(&wish, 21_000, Instant::now() + PATIENCE, &|| true)
            .unwrap()
    };

    assert!(ask(&songs[1]).is_empty());
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    ask(&songs[2]);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

/// A player of 8 songs from as many albums, the DJ on often; each question takes `takes`.
fn slow_dj(dir: &Path, takes: Duration) -> (Player, Vec<Song>, Arc<AtomicUsize>) {
    let (half, _) = crossbeam_channel::unbounded();
    // Nobody holds the other end: downloads are not held.
    let (_, release) = crossbeam_channel::unbounded();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let mut songs = Source::random(&demo, 40).unwrap();
    let mut albums = std::collections::HashSet::new();
    songs.retain(|song| albums.insert(song.album_id.clone()));
    songs.truncate(8);
    let asked = Arc::new(AtomicUsize::new(0));
    let slow = Held {
        demo,
        half,
        release,
        aborts: false,
        downloads: Arc::default(),
        company_takes: takes,
        asked: asked.clone(),
        broken: Vec::new(),
        scored: Arc::default(),
        past: Past::default(),
    };
    let history = dir.join("history.yaml");
    let library = Library::with(Ok(Arc::new(slow)), dir, u64::MAX, history).unwrap();
    for song in &songs {
        library.fetch(song).unwrap();
    }
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    settings.dj = Dj::Often;
    let cache = dir.to_path_buf();
    let player = Player::with_library(SettingsCell::new(settings), library, cache).unwrap();
    player.put_on(songs.clone(), 0, Box::new(Silence), Guests::Welcome);

    (player, songs, asked)
}

/// Skips to each of `songs` in turn.
fn skip_to(player: &Player, songs: &[Song]) {
    for song in songs {
        player.skip();
        let id = song.id.clone();
        assert!(until(player, |status| {
            status.song.as_ref().is_some_and(|now| now.id == id)
        }));
    }
}

/// How long one question takes in the tests of which are dropped: longer than the skips.
const A_QUESTION: Duration = Duration::from_secs(3);

#[test]
fn a_question_overtaken_while_it_waits_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (player, songs, asked) = slow_dj(dir.path(), A_QUESTION);
    let id = songs[0].id.clone();
    assert!(until(&player, |status| {
        status.song.as_ref().is_some_and(|now| now.id == id)
    }));
    skip_to(&player, &songs[1..6]);

    // The one under way and the latest one; each waiting one would add its own time.
    std::thread::sleep(A_QUESTION * 3);
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn no_question_is_begun_once_the_player_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let (player, songs, asked) = slow_dj(dir.path(), A_QUESTION);
    let id = songs[0].id.clone();
    assert!(until(&player, |status| {
        status.song.as_ref().is_some_and(|now| now.id == id)
    }));
    skip_to(&player, &songs[1..2]);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    drop(player);

    std::thread::sleep(A_QUESTION * 2);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

/// A library over the demo world whose scores fail for `broken`, with the count of scores
/// asked and `count` of its songs.
fn scoring(
    count: usize,
    broken: &[usize],
) -> (tempfile::TempDir, Library, Arc<AtomicUsize>, Vec<Song>) {
    let dir = tempfile::tempdir().unwrap();
    let (half, _) = crossbeam_channel::unbounded();
    let (_, release) = crossbeam_channel::unbounded();
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let songs = Source::random(&demo, count).unwrap();
    let scored = Arc::new(AtomicUsize::new(0));
    let held = Held {
        demo,
        half,
        release,
        aborts: false,
        downloads: Arc::default(),
        company_takes: Duration::ZERO,
        asked: Arc::default(),
        broken: broken.iter().map(|&at| songs[at].id.clone()).collect(),
        scored: scored.clone(),
        past: Past::default(),
    };
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(held)), dir.path(), u64::MAX, history).unwrap();
    (dir, library, scored, songs)
}

#[test]
fn a_score_that_fails_leaves_that_song_at_the_end() {
    let (_dir, library, _, songs) = scoring(8, &[2, 5]);
    let broken = [songs[2].id.clone(), songs[5].id.clone()];

    let ordered = library.smoothed(songs, &|| true).unwrap().unwrap();

    let last: Vec<String> = ordered[6..].iter().map(|song| song.id.clone()).collect();
    assert_eq!(last, broken);
}

#[test]
fn scores_that_fail_in_a_row_fail_the_order() {
    let (_dir, library, scored, songs) = scoring(8, &[2, 3, 4]);

    let failed = library.smoothed(songs, &|| true).unwrap_err();

    assert_eq!(failed.to_string(), "AudioMuse-AI: status 500");
    assert_eq!(scored.load(Ordering::SeqCst), 5, "asked on after giving up");
}

#[test]
fn no_score_at_all_fails_with_the_reason() {
    let (_dir, library, _, songs) = scoring(2, &[0, 1]);

    let failed = library.smoothed(songs, &|| true).unwrap_err();

    assert_eq!(failed.to_string(), "AudioMuse-AI: status 500");
}

#[test]
fn an_order_nobody_waits_for_stops_asking() {
    let (_dir, library, scored, songs) = scoring(8, &[]);
    let looked = std::cell::Cell::new(0);
    let wanted = || {
        looked.set(looked.get() + 1);
        looked.get() <= 3
    };

    let ordered = library.smoothed(songs, &wanted).unwrap();

    assert!(ordered.is_none());
    assert_eq!(scored.load(Ordering::SeqCst), 3);
}

#[test]
fn only_the_first_two_thousand_songs_are_asked_about() {
    let (_dir, library, scored, mut songs) = scoring(8, &[]);
    let unknown = |n: usize| Song {
        id: format!("unknown-{n}"),
        ..Song::default()
    };
    songs.extend((0..2000).map(unknown));

    let ordered = library.smoothed(songs, &|| true).unwrap().unwrap();

    assert_eq!(ordered.len(), 2008);
    assert_eq!(scored.load(Ordering::SeqCst), 2000);
}
