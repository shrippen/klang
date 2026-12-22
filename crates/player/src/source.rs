//! Where songs and their sound data come from: the servers, or (feature "demo") a made-up
//! world.
//!
//! ```text
//!  Library ──▶ dyn Source ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!                         ├─▶ Unset(why)                             servers not usable
//!                         └─▶ Demo (feature "demo")                  for screenshots
//! ```

use std::path::Path;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, Lyrics, Mark, Markable, Playlist,
    Scrobble, Song,
};

use crate::connect;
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
    fn has_audiomuse(&self) -> bool;

    fn song(&self, id: &str) -> Result<Song, Error>;

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error>;

    fn random(&self, count: usize) -> Result<Vec<Song>, Error>;

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error>;

    fn genres(&self) -> Result<Vec<Genre>, Error>;

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error>;

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error>;

    fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error>;

    /// The songs of the artist called `name` heard most, up to `count`.
    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error>;

    fn playlists(&self) -> Result<Vec<Playlist>, Error>;

    fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error>;

    /// Makes a playlist of `song_ids` and gives it back.
    fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error>;

    /// Appends `song_ids` to a playlist.
    fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error>;

    fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error>;

    fn delete_playlist(&self, id: &str) -> Result<(), Error>;

    /// Takes the song at place `index` (from 0) out of a playlist.
    fn remove_from_playlist(&self, id: &str, index: usize) -> Result<(), Error>;

    /// Writes a playlist's songs anew, in the order of `song_ids`.
    fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Result<(), Error>;

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error>;

    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error>;

    fn lyrics(&self, id: &str) -> Result<Lyrics, Error>;

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error>;

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error>;

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error>;

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error>;

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error>;

    /// Hours heard per year and album; `log` is klang's own history file.
    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String>;

    /// Writes the audio file of `song` as `delivery` says to `to`, growing; `progress` gets
    /// the bytes written so far (flushed) after each chunk. A failure may leave a part of
    /// the file.
    fn download(
        &self,
        song: &Song,
        delivery: Delivery,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error>;

    /// Writes the picture `id` (a song's or album's `cover`), `size` pixels wide, to `to`.
    fn cover(&self, id: &str, size: u32, to: &Path) -> Result<(), Error>;
}

/// Navidrome for songs and files, AudioMuse-AI (if set up) for what sounds like what.
pub(crate) struct Servers {
    navidrome: klang_navidrome::Client,
    audiomuse: Option<klang_audiomuse::Client>,
}

impl Servers {
    pub(crate) fn open(settings: &Settings) -> Result<Servers, Error> {
        let navidrome = connect::navidrome_client(settings).map_err(nd)?;
        let audiomuse = connect::audiomuse_client(settings).map_err(am)?;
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
    fn has_audiomuse(&self) -> bool {
        self.audiomuse.is_some()
    }

    fn song(&self, id: &str) -> Result<Song, Error> {
        self.navidrome.song(id).map_err(nd)
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        self.navidrome.search(query, limit).map_err(nd)
    }

    fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.random(count).map_err(nd)
    }

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error> {
        self.navidrome.albums(order, count, offset).map_err(nd)
    }

    fn genres(&self) -> Result<Vec<Genre>, Error> {
        self.navidrome.genres().map_err(nd)
    }

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        self.navidrome.album(id).map_err(nd)
    }

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        self.navidrome.artist(id).map_err(nd)
    }

    fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error> {
        self.navidrome.artist_info(id).map_err(nd)
    }

    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.top_songs(name, count).map_err(nd)
    }

    fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        self.navidrome.playlists().map_err(nd)
    }

    fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        self.navidrome.playlist(id).map_err(nd)
    }

    fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        self.navidrome.create_playlist(name, song_ids).map_err(nd)
    }

    fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        self.navidrome.add_to_playlist(id, song_ids).map_err(nd)
    }

    fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        self.navidrome.rename_playlist(id, name).map_err(nd)
    }

    fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        self.navidrome.delete_playlist(id).map_err(nd)
    }

    fn remove_from_playlist(&self, id: &str, index: usize) -> Result<(), Error> {
        self.navidrome
            .remove_from_playlist(id, &[index])
            .map_err(nd)
    }

    fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        self.navidrome.set_playlist_songs(id, song_ids).map_err(nd)
    }

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        self.navidrome.scrobble(id, kind).map_err(nd)
    }

    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        self.navidrome.mark(what, id, mark).map_err(nd)
    }

    fn lyrics(&self, id: &str) -> Result<Lyrics, Error> {
        self.navidrome.lyrics(id).map_err(nd)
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

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        self.muse()?.transition(from, to).map_err(am)
    }

    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String> {
        history::read(log).map(|log| history::shares(&log))
    }

    fn download(
        &self,
        song: &Song,
        delivery: Delivery,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        self.navidrome
            .download_to(&song.id, delivery, to, progress)
            .map_err(nd)
    }

    fn cover(&self, id: &str, size: u32, to: &Path) -> Result<(), Error> {
        self.navidrome.cover(id, size, to).map_err(nd)
    }
}

/// Stands in for servers that cannot be opened (no address, a bad one): every ask fails
/// with the same reason, so the player still opens and the settings can be fixed.
pub(crate) struct Unset(pub(crate) Error);

impl Source for Unset {
    fn has_audiomuse(&self) -> bool {
        false
    }

    fn song(&self, _: &str) -> Result<Song, Error> {
        Err(self.0.clone())
    }

    fn search(&self, _: &str, _: usize) -> Result<Hits, Error> {
        Err(self.0.clone())
    }

    fn random(&self, _: usize) -> Result<Vec<Song>, Error> {
        Err(self.0.clone())
    }

    fn albums(&self, _: AlbumOrder, _: usize, _: usize) -> Result<Vec<Album>, Error> {
        Err(self.0.clone())
    }

    fn genres(&self) -> Result<Vec<Genre>, Error> {
        Err(self.0.clone())
    }

    fn album(&self, _: &str) -> Result<(Album, Vec<Song>), Error> {
        Err(self.0.clone())
    }

    fn artist(&self, _: &str) -> Result<(Artist, Vec<Album>), Error> {
        Err(self.0.clone())
    }

    fn artist_info(&self, _: &str) -> Result<ArtistInfo, Error> {
        Err(self.0.clone())
    }

    fn top_songs(&self, _: &str, _: usize) -> Result<Vec<Song>, Error> {
        Err(self.0.clone())
    }

    fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        Err(self.0.clone())
    }

    fn playlist(&self, _: &str) -> Result<(Playlist, Vec<Song>), Error> {
        Err(self.0.clone())
    }

    fn create_playlist(&self, _: &str, _: &[String]) -> Result<Playlist, Error> {
        Err(self.0.clone())
    }

    fn add_to_playlist(&self, _: &str, _: &[String]) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn rename_playlist(&self, _: &str, _: &str) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn delete_playlist(&self, _: &str) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn remove_from_playlist(&self, _: &str, _: usize) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn set_playlist_songs(&self, _: &str, _: &[String]) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn scrobble(&self, _: &str, _: Scrobble) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn mark(&self, _: Markable, _: &str, _: Mark) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn lyrics(&self, _: &str) -> Result<Lyrics, Error> {
        Err(self.0.clone())
    }

    fn similar(&self, _: &str, _: usize) -> Result<Vec<Neighbour>, Error> {
        Err(self.0.clone())
    }

    fn describe(&self, _: &str, _: usize) -> Result<Vec<Song>, Error> {
        Err(self.0.clone())
    }

    fn path(&self, _: &str, _: &str, _: usize) -> Result<Vec<Song>, Error> {
        Err(self.0.clone())
    }

    fn scores(&self, _: &[String]) -> Result<Vec<Score>, Error> {
        Err(self.0.clone())
    }

    fn plan(&self, _: &str, _: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        Err(self.0.clone())
    }

    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String> {
        history::read(log).map(|log| history::shares(&log))
    }

    fn download(
        &self,
        _: &Song,
        _: Delivery,
        _: &Path,
        _: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        Err(self.0.clone())
    }

    fn cover(&self, _: &str, _: u32, _: &Path) -> Result<(), Error> {
        Err(self.0.clone())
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

    /// The check reads a blank AudioMuse-AI address as "not set up"; opening must too.
    #[test]
    fn a_blank_audiomuse_address_opens_without_it() {
        let mut settings = Settings::default();
        settings.navidrome.url = "http://music.lan ".into();
        settings.audiomuse.url = "  ".into();
        let servers = Servers::open(&settings).expect("opens");
        assert!(!servers.has_audiomuse());
    }
}
