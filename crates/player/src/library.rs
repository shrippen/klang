//! The music behind every mode: Navidrome for songs and files, AudioMuse-AI for what
//! sounds like what. Files are downloaded once and kept in the cache.
//!
//! ```text
//!  Library ──▶ dyn Source   (`source.rs`: the servers, or the demo with feature "demo")
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{Album, AlbumOrder, Scrobble, Song};

use crate::cache::AudioCache;
use crate::catalog::{self, Sound};
use crate::history::{self, Heard, YearShare};
use crate::settings::Settings;
use crate::source::{Servers, Source, Unset};

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Navidrome(String),
    /// The server has no such item (a deleted album, say).
    NotFound,
    AudioMuse(String),
    /// AudioMuse-AI is not set up.
    NoAudioMuse,
    Cache(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Navidrome(why) => write!(f, "Navidrome: {why}"),
            Error::NotFound => write!(f, "Navidrome: no such item"),
            Error::AudioMuse(why) => write!(f, "AudioMuse-AI: {why}"),
            Error::NoAudioMuse => write!(f, "AudioMuse-AI is not set up"),
            Error::Cache(why) => write!(f, "cache: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// Cheap to clone; every clone talks to the same servers and cache.
#[derive(Clone)]
pub struct Library {
    source: Arc<dyn Source>,
    audio: AudioCache,
    history: Arc<PathBuf>,
}

impl Library {
    /// Servers that are not set up or not valid give a library that fails every ask with
    /// that reason; only the cache folder can make this fail.
    pub fn open(settings: &Settings, cache: &Path) -> Result<Library, Error> {
        let source: Arc<dyn Source> = match Servers::open(settings) {
            Ok(servers) => Arc::new(servers),
            Err(why) => Arc::new(Unset(why)),
        };

        let cache_bytes = (settings.cache.audio_gb * GB) as u64;
        Library::with(source, cache, cache_bytes, history::path())
    }

    /// The made-up library of the demo world in `world` (world.json); nothing leaves this
    /// machine, and nothing is written outside `cache`.
    #[cfg(feature = "demo")]
    pub fn demo(world: &Path, cache: &Path) -> Result<Library, Error> {
        let demo = crate::demo::Demo::load(world).map_err(Error::Cache)?;
        Library::with(Arc::new(demo), cache, u64::MAX, cache.join("history.yaml"))
    }

    fn with(
        source: Arc<dyn Source>,
        cache: &Path,
        cache_bytes: u64,
        history: PathBuf,
    ) -> Result<Library, Error> {
        let audio_dir = cache.join("audio");
        std::fs::create_dir_all(&audio_dir).map_err(|e| Error::Cache(e.to_string()))?;
        Ok(Library {
            source,
            audio: AudioCache::new(audio_dir, cache_bytes),
            history: Arc::new(history),
        })
    }

    pub fn has_audiomuse(&self) -> bool {
        self.source.has_audiomuse()
    }

    pub fn song(&self, id: &str) -> Result<Song, Error> {
        self.source.song(id)
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Song>, Error> {
        self.source.search(query, limit)
    }

    pub fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        self.source.random(count)
    }

    pub fn albums(
        &self,
        order: AlbumOrder,
        count: usize,
        offset: usize,
    ) -> Result<Vec<Album>, Error> {
        self.source.albums(order, count, offset)
    }

    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        self.source.album(id)
    }

    /// Albums with their songs, e.g. for a shelf, a garden or a street. Blocking: one
    /// request per album.
    pub fn shelf(&self, order: AlbumOrder, count: usize) -> Result<Vec<(Album, Vec<Song>)>, Error> {
        let albums = self.albums(order, count, 0)?;
        Ok(albums
            .iter()
            .filter_map(|album| self.album(&album.id).ok())
            .collect())
    }

    pub(crate) fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        self.source.scrobble(id, kind)
    }

    /// Songs that sound like `id`, nearest first.
    pub fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        self.source.similar(id, count)
    }

    /// Songs that match a description, e.g. "rain on a tin roof".
    pub fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.source.describe(text, count)
    }

    /// Stepping stones from one song to another, ending on `to`.
    pub fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        self.source.path(from, to, steps)
    }

    /// Tempo, energy, key, moods and genres as AudioMuse-AI hears them.
    pub fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.source.scores(ids)
    }

    /// Up to `count` songs placed by how they sound. Blocking: one score request per song.
    pub fn catalog(&self, count: usize) -> Result<Vec<Sound>, Error> {
        self.sounds(self.random(count)?)
    }

    /// `songs` placed by how they sound; songs AudioMuse-AI does not know are left out.
    /// Blocking: one score request per song.
    pub fn sounds(&self, songs: Vec<Song>) -> Result<Vec<Sound>, Error> {
        let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
        let scores = self.scores(&ids)?;
        Ok(catalog::from_scores(songs, &scores))
    }

    /// Hours heard per year and album, from klang's own log (and the demo's past).
    pub fn history(&self) -> Result<Vec<YearShare>, String> {
        self.source.history(&self.history)
    }

    /// The history with each album and its songs, best first. Blocking: one request per
    /// album heard.
    pub fn heard(&self) -> Result<Vec<Heard>, String> {
        Ok(history::heard(self.history()?, |id| self.album(id)))
    }

    pub(crate) fn history_file(&self) -> &Path {
        &self.history
    }

    pub(crate) fn server_plan(
        &self,
        from: &str,
        to: &str,
    ) -> Result<klang_audiomuse::ServerPlan, Error> {
        self.source.plan(from, to)
    }

    /// The local file of `song`, downloading it first if needed. Blocking; asked for the
    /// same song at once, it downloads once and the others wait.
    pub fn fetch(&self, song: &Song) -> Result<PathBuf, Error> {
        self.audio.get(&song.id, &song.suffix, |path| {
            self.source.download(song, path)
        })
    }

    /// Drops the local file of song `id` (it would not play); the next fetch downloads it
    /// again. Blocking while that song is being downloaded.
    pub fn forget(&self, id: &str) {
        self.audio.forget(id);
    }
}
