//! A song begins while its download is held halfway, and plays on after it is released.
//!
//! ```text
//!  Held::download: writes half ─▶ progress ─▶ signals `half` ─▶ waits for `release`
//!                                                         ▲
//!  test: start(song) ─▶ sounds, position moves ───────────┘ then release, plays on
//! ```

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{Album, AlbumOrder, Artist, Hits, Lyrics, Mark, Markable, Scrobble, Song};

use super::Library;
use crate::demo::Demo;
use crate::history::YearShare;
use crate::library::Error;
use crate::source::Source;
use crate::{Event, Player, Settings, SettingsCell, Silence, Start};

const WORLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/world.json");
const SILENT: &str = "alsa:null";
const PATIENCE: Duration = Duration::from_secs(20);
/// Seconds into the song that show it really plays.
const MOVED_S: f64 = 0.5;

/// The demo world, but its downloads stop halfway until released.
struct Held {
    demo: Demo,
    half: Sender<()>,
    release: Receiver<()>,
}

impl Source for Held {
    fn download(&self, song: &Song, to: &Path, progress: &mut dyn FnMut(u64)) -> Result<(), Error> {
        let whole = to.with_extension("whole");
        self.demo.render(song, &whole).map_err(Error::Cache)?;
        let bytes = std::fs::read(&whole).map_err(|why| Error::Cache(why.to_string()))?;
        let _ = std::fs::remove_file(&whole);

        let half = bytes.len() / 2;
        std::fs::write(to, &bytes[..half]).map_err(|why| Error::Cache(why.to_string()))?;
        progress(half as u64);
        let _ = self.half.send(());
        let _ = self.release.recv_timeout(PATIENCE);

        std::fs::write(to, &bytes).map_err(|why| Error::Cache(why.to_string()))?;
        progress(bytes.len() as u64);

        Ok(())
    }

    fn has_audiomuse(&self) -> bool {
        Source::has_audiomuse(&self.demo)
    }

    fn song(&self, id: &str) -> Result<Song, Error> {
        Source::song(&self.demo, id)
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        Source::search(&self.demo, query, limit)
    }

    fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        Source::random(&self.demo, count)
    }

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error> {
        Source::albums(&self.demo, order, count, offset)
    }

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        Source::album(&self.demo, id)
    }

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        Source::artist(&self.demo, id)
    }

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        Source::scrobble(&self.demo, id, kind)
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

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        Source::path(&self.demo, from, to, steps)
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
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

#[test]
fn a_song_plays_while_its_download_is_held_halfway() {
    let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, Into::into);
    let dir = base.join(format!("klang-stream-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let (half, half_rx) = crossbeam_channel::bounded(1);
    let (release_tx, release) = crossbeam_channel::bounded(1);
    let demo = Demo::load(Path::new(WORLD)).unwrap();
    let song = Source::random(&demo, 1).unwrap().remove(0);
    let held = Held {
        demo,
        half,
        release,
    };
    let library = Library::with(Arc::new(held), &dir, u64::MAX, dir.join("history.yaml")).unwrap();

    // Silent: nobody hears a test run.
    let mut settings = Settings::default();
    settings.output.device = Some(SILENT.to_string());
    let player = Player::with_library(SettingsCell::new(settings), library, dir.clone()).unwrap();
    player.start(song.clone(), Some(Box::new(Silence)), Start::Cut);

    half_rx.recv_timeout(PATIENCE).expect("the download began");
    let plays = until(&player, |status| {
        status.song.as_ref().is_some_and(|s| s.id == song.id) && status.position_s > MOVED_S
    });
    let heard: Vec<Event> = player.events().try_iter().collect();
    let file = dir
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
    let _ = std::fs::remove_dir_all(&dir);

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
