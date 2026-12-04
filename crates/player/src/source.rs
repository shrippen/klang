//! Where songs and their sound data come from: the servers, or (feature "demo") a made-up
//! world.
//!
//! ```text
//!  Library ──▶ dyn Source ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!                         └─▶ Demo (feature "demo")                  for screenshots
//! ```

use std::path::Path;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{Album, AlbumOrder, Scrobble, Song};

use crate::history::{self, YearShare};
use crate::library::Error;
use crate::settings::Settings;

fn nd(error: klang_navidrome::Error) -> Error {
    match error {
        klang_navidrome::Error::NotFound => Error::NotFound,
        other => Error::Navidrome(other.to_string()),
    }
}

fn am(error: klang_audiomuse::Error) -> Error {
    Error::AudioMuse(error.to_string())
}

/// What `Library` asks of its songs' origin. Blocking.
pub(crate) trait Source: Send + Sync {
    /// The origin answers.
    fn check(&self) -> Result<(), Error>;

    fn has_audiomuse(&self) -> bool;

    fn song(&self, id: &str) -> Result<Song, Error>;

    fn search(&self, query: &str, limit: usize) -> Result<Vec<Song>, Error>;

    fn random(&self, count: usize) -> Result<Vec<Song>, Error>;

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error>;

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error>;

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error>;

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error>;

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error>;

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error>;

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error>;

    fn plan(&self, from: &str, to: &str) -> Result<klang_dsp::Plan, Error>;

    /// Hours heard per year and album; `log` is klang's own history file.
    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String>;

    /// Writes the audio file of `song` to `to`.
    fn download(&self, song: &Song, to: &Path) -> Result<(), Error>;
}

/// Navidrome for songs and files, AudioMuse-AI (if set up) for what sounds like what.
pub(crate) struct Servers {
    navidrome: klang_navidrome::Client,
    audiomuse: Option<klang_audiomuse::Client>,
}

impl Servers {
    pub(crate) fn open(settings: &Settings) -> Result<Servers, Error> {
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
        Ok(Servers {
            navidrome,
            audiomuse,
        })
    }

    fn muse(&self) -> Result<&klang_audiomuse::Client, Error> {
        self.audiomuse.as_ref().ok_or(Error::NoAudioMuse)
    }

    /// Library songs for server ids; ids the library does not know are left out.
    fn songs(&self, ids: &[String]) -> Vec<Song> {
        ids.iter().filter_map(|id| self.song(id).ok()).collect()
    }
}

impl Source for Servers {
    fn check(&self) -> Result<(), Error> {
        self.navidrome.ping().map_err(nd)?;
        if let Some(audiomuse) = &self.audiomuse {
            audiomuse.health().map_err(am)?;
        }
        Ok(())
    }

    fn has_audiomuse(&self) -> bool {
        self.audiomuse.is_some()
    }

    fn song(&self, id: &str) -> Result<Song, Error> {
        self.navidrome.song(id).map_err(nd)
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.search(query, limit).map_err(nd)
    }

    fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.random(count).map_err(nd)
    }

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error> {
        self.navidrome.albums(order, count, offset).map_err(nd)
    }

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        self.navidrome.album(id).map_err(nd)
    }

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        self.navidrome.scrobble(id, kind).map_err(nd)
    }

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        self.muse()?.similar(id, count).map_err(am)
    }

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        let ids = self.muse()?.search_text(text, count).map_err(am)?;
        Ok(self.songs(&ids))
    }

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        let ids = self.muse()?.path(from, to, steps).map_err(am)?;
        Ok(self.songs(&ids))
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.muse()?.scores(ids).map_err(am)
    }

    fn plan(&self, from: &str, to: &str) -> Result<klang_dsp::Plan, Error> {
        self.muse()?.transition(from, to).map_err(am)
    }

    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String> {
        history::read(log).map(|log| history::shares(&log))
    }

    fn download(&self, song: &Song, to: &Path) -> Result<(), Error> {
        self.navidrome.download(&song.id, to).map_err(nd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Navidrome's "no such item" (code 70) stays a not-found, not a server error.
    #[test]
    fn navidromes_not_found_is_not_found() {
        assert_eq!(nd(klang_navidrome::Error::NotFound), Error::NotFound);
    }
}
