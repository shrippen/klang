//! The music behind every mode: Navidrome for songs and files, AudioMuse-AI for what
//! sounds like what. Files are downloaded once and kept in the cache.
//!
//! ```text
//!  Library ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!          └─▶ Demo (feature "demo")                   made-up library for screenshots
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{Album, AlbumOrder, Scrobble, Song, Star};

use crate::catalog::{self, Sound};
use crate::history::{self, YearShare};
use crate::settings::Settings;

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Navidrome(String),
    AudioMuse(String),
    /// AudioMuse-AI is not set up.
    NoAudioMuse,
    Cache(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Navidrome(why) => write!(f, "Navidrome: {why}"),
            Error::AudioMuse(why) => write!(f, "AudioMuse-AI: {why}"),
            Error::NoAudioMuse => write!(f, "AudioMuse-AI is not set up"),
            Error::Cache(why) => write!(f, "cache: {why}"),
        }
    }
}

impl std::error::Error for Error {}

fn nd(error: klang_navidrome::Error) -> Error {
    Error::Navidrome(error.to_string())
}

fn am(error: klang_audiomuse::Error) -> Error {
    Error::AudioMuse(error.to_string())
}

#[derive(Clone)]
enum Source {
    Servers {
        navidrome: klang_navidrome::Client,
        audiomuse: Option<klang_audiomuse::Client>,
    },
    #[cfg(feature = "demo")]
    Demo(Arc<crate::demo::Demo>),
}

/// Cheap to clone; every clone talks to the same servers and cache.
#[derive(Clone)]
pub struct Library {
    source: Source,
    audio_dir: PathBuf,
    cache_bytes: u64,
    history: Arc<PathBuf>,
}

impl Library {
    pub fn open(settings: &Settings, cache: &Path) -> Result<Library, Error> {
        let config = klang_navidrome::Config {
            url: settings.navidrome.url.clone(),
            user: settings.navidrome.user.clone(),
            password: settings.navidrome.password.clone(),
        };
        let navidrome = klang_navidrome::Client::new(&config).map_err(nd)?;
        let audiomuse = match settings.audiomuse.url.is_empty() {
            true => None,
            false => Some(
                klang_audiomuse::Client::new(&settings.audiomuse.url, &settings.audiomuse.token)
                    .map_err(am)?,
            ),
        };

        let cache_bytes = (settings.cache.audio_gb * GB) as u64;
        Library::with(
            Source::Servers {
                navidrome,
                audiomuse,
            },
            cache,
            cache_bytes,
            history::path(),
        )
    }

    /// The made-up library of the demo world in `world` (world.json); nothing leaves this
    /// machine, and nothing is written outside `cache`.
    #[cfg(feature = "demo")]
    pub fn demo(world: &Path, cache: &Path) -> Result<Library, Error> {
        let demo = crate::demo::Demo::load(world).map_err(Error::Cache)?;
        Library::with(
            Source::Demo(Arc::new(demo)),
            cache,
            u64::MAX,
            cache.join("history.yaml"),
        )
    }

    fn with(
        source: Source,
        cache: &Path,
        cache_bytes: u64,
        history: PathBuf,
    ) -> Result<Library, Error> {
        let audio_dir = cache.join("audio");
        std::fs::create_dir_all(&audio_dir).map_err(|e| Error::Cache(e.to_string()))?;
        Ok(Library {
            source,
            audio_dir,
            cache_bytes,
            history: Arc::new(history),
        })
    }

    /// Both servers answer (AudioMuse-AI only when set up).
    pub fn check(&self) -> Result<(), Error> {
        let (navidrome, audiomuse) = match &self.source {
            Source::Servers {
                navidrome,
                audiomuse,
            } => (navidrome, audiomuse),
            #[cfg(feature = "demo")]
            Source::Demo(_) => return Ok(()),
        };
        navidrome.ping().map_err(nd)?;
        if let Some(audiomuse) = audiomuse {
            audiomuse.health().map_err(am)?;
        }
        Ok(())
    }

    pub fn has_audiomuse(&self) -> bool {
        match &self.source {
            Source::Servers { audiomuse, .. } => audiomuse.is_some(),
            #[cfg(feature = "demo")]
            Source::Demo(_) => true,
        }
    }

    pub fn song(&self, id: &str) -> Result<Song, Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.song(id).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(demo) => demo
                .song(id)
                .ok_or_else(|| Error::Navidrome("no such song".into())),
        }
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<Song>, Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.search(query, limit).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(demo) => Ok(demo.search(query, limit)),
        }
    }

    pub fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.random(count).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(demo) => Ok(demo.random(count)),
        }
    }

    pub fn albums(
        &self,
        order: AlbumOrder,
        count: usize,
        offset: usize,
    ) -> Result<Vec<Album>, Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.albums(order, count, offset).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(demo) => Ok(demo.albums(order, count, offset)),
        }
    }

    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.album(id).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(demo) => demo
                .album(id)
                .ok_or_else(|| Error::Navidrome("no such album".into())),
        }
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

    pub fn star(&self, id: &str, star: Star) -> Result<(), Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.star(id, star).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(_) => Ok(()),
        }
    }

    pub(crate) fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.scrobble(id, kind).map_err(nd),
            #[cfg(feature = "demo")]
            Source::Demo(_) => Ok(()),
        }
    }

    fn muse(&self) -> Result<&klang_audiomuse::Client, Error> {
        match &self.source {
            Source::Servers { audiomuse, .. } => audiomuse.as_ref().ok_or(Error::NoAudioMuse),
            #[cfg(feature = "demo")]
            Source::Demo(_) => Err(Error::NoAudioMuse),
        }
    }

    /// Songs that sound like `id`, nearest first.
    pub fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        #[cfg(feature = "demo")]
        if let Source::Demo(demo) = &self.source {
            return Ok(demo.similar(id, count));
        }
        self.muse()?.similar(id, count).map_err(am)
    }

    /// Songs that match a description, e.g. "rain on a tin roof".
    pub fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        #[cfg(feature = "demo")]
        if let Source::Demo(demo) = &self.source {
            return Ok(demo.describe(text, count));
        }
        let ids = self.muse()?.search_text(text, count).map_err(am)?;
        Ok(self.songs(&ids))
    }

    /// Stepping stones from one song to another, ending on `to`.
    pub fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        #[cfg(feature = "demo")]
        if let Source::Demo(demo) = &self.source {
            return Ok(demo.path(from, to, steps));
        }
        let ids = self.muse()?.path(from, to, steps).map_err(am)?;
        Ok(self.songs(&ids))
    }

    /// Tempo, energy, key, moods and genres as AudioMuse-AI hears them.
    pub fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        #[cfg(feature = "demo")]
        if let Source::Demo(demo) = &self.source {
            return Ok(demo.scores(ids));
        }
        self.muse()?.scores(ids).map_err(am)
    }

    /// Up to `count` songs placed by how they sound. Blocking: one score request per song.
    pub fn catalog(&self, count: usize) -> Result<Vec<Sound>, Error> {
        let songs = self.random(count)?;
        let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
        let scores = self.scores(&ids)?;
        Ok(catalog::from_scores(songs, &scores))
    }

    /// Hours heard per year and album, from klang's own log (and the demo's past).
    pub fn history(&self) -> Vec<YearShare> {
        #[cfg(feature = "demo")]
        if let Source::Demo(demo) = &self.source {
            return demo.history();
        }
        history::shares(&history::read(&self.history))
    }

    pub(crate) fn history_file(&self) -> &Path {
        &self.history
    }

    pub(crate) fn server_plan(&self, from: &str, to: &str) -> Result<klang_dsp::Plan, Error> {
        self.muse()?.transition(from, to).map_err(am)
    }

    /// Library songs for server ids; ids the library does not know are left out.
    fn songs(&self, ids: &[String]) -> Vec<Song> {
        ids.iter().filter_map(|id| self.song(id).ok()).collect()
    }

    /// The local file of `song`, downloading it first if needed. Blocking.
    pub fn fetch(&self, song: &Song) -> Result<PathBuf, Error> {
        let path = self.audio_dir.join(format!("{}.{}", song.id, song.suffix));
        if path.exists() {
            return Ok(path);
        }
        match &self.source {
            Source::Servers { navidrome, .. } => navidrome.download(&song.id, &path).map_err(nd)?,
            #[cfg(feature = "demo")]
            Source::Demo(demo) => demo.render(song, &path).map_err(Error::Cache)?,
        }
        self.trim(&path);
        Ok(path)
    }

    /// Drops the oldest downloads until the cache fits its size again; `keep` stays.
    fn trim(&self, keep: &Path) {
        let Ok(entries) = std::fs::read_dir(&self.audio_dir) else {
            return;
        };
        let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), entry.path()))
            })
            .collect();
        files.sort();

        let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
        for (_, len, path) in files {
            if total <= self.cache_bytes {
                return;
            }
            if path == keep {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
            }
        }
    }
}
