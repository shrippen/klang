//! Where songs and their sound data come from: the servers, or (feature "demo") a made-up
//! world.
//!
//! ```text
//!  Library ──▶ dyn Source ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!                         └─▶ Demo (feature "demo")                  for screenshots
//! ```

use std::path::Path;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark,
    Markable, PlayQueue, Playlist, Rules, Scrobble, SmartList, Song,
};

use crate::connect;
use crate::history::{self, Listen, YearShare};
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

/// The hours per year and album in klang's own history file.
pub(crate) fn own_history(log: &Path) -> Result<Vec<YearShare>, String> {
    history::read(log).map(|log| history::shares(&log))
}

/// What `Library` asks of its songs' origin. Blocking.
pub(crate) trait Source: Send + Sync {
    fn has_audiomuse(&self) -> bool;

    fn song(&self, id: &str) -> Result<Song, Error>;

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error>;

    fn random(&self, count: usize) -> Result<Vec<Song>, Error>;

    /// Songs of the years `from` to `to`, both included, in random order.
    fn random_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error>;

    /// The songs with a heart.
    fn starred(&self) -> Result<Vec<Song>, Error>;

    fn albums(&self, order: AlbumOrder, count: usize, offset: usize) -> Result<Vec<Album>, Error>;

    fn genres(&self) -> Result<Vec<Genre>, Error>;

    fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error>;
    /// The notes on an album, "" if there are none.
    fn album_notes(&self, id: &str) -> Result<String, Error>;

    fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error>;
    fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error>;

    /// The songs of the artist called `name` heard most, up to `count`.
    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error>;

    /// The internet radio stations kept beside the library.
    fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error>;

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

    /// The person said yes to a readable sign-in at the server `url`.
    fn allow_plain_login(&self, _url: &str) {}

    /// The server the rules' sign-in would send the password to readable, without a yes to that.
    fn login_needs_yes(&self) -> Result<Option<String>, Error> {
        Ok(None)
    }

    /// Fails if smart playlists cannot be written (no sign-in).
    fn check_rules_access(&self) -> Result<(), Error>;

    /// A playlist's name and rules.
    fn smart_list(&self, id: &str) -> Result<SmartList, Error>;

    fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error>;

    fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error>;

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error>;

    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error>;

    fn lyrics(&self, id: &str) -> Result<Lyrics, Error>;

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error>;

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error>;

    /// Songs that go well with the song `id`; none if no server knows any.
    fn company(&self, id: &str, count: usize) -> Result<Vec<Song>, Error>;

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error>;

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error>;

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error>;

    /// Hours heard per year and album; `log` is klang's own history file.
    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String>;

    /// A past to look back on in place of klang's own log: only the demo has one.
    fn made_past(&self) -> Option<Vec<Listen>> {
        None
    }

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

    /// The queue kept on the server for all the person's devices, if one is.
    fn play_queue(&self) -> Result<Option<PlayQueue>, Error>;

    /// Keeps `song_ids` there, standing at `current`, saved by `device`.
    fn save_play_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error>;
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

    fn random_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error> {
        self.navidrome.random_years(count, from, to).map_err(nd)
    }

    fn starred(&self) -> Result<Vec<Song>, Error> {
        self.navidrome.starred().map_err(nd)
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

    fn album_notes(&self, id: &str) -> Result<String, Error> {
        self.navidrome.album_notes(id).map_err(nd)
    }

    fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.top_songs(name, count).map_err(nd)
    }

    fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error> {
        self.navidrome.internet_radios().map_err(nd)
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

    fn allow_plain_login(&self, url: &str) {
        self.navidrome.allow_plain_login(url);
    }

    fn login_needs_yes(&self) -> Result<Option<String>, Error> {
        self.navidrome.login_needs_yes().map_err(nd)
    }

    fn check_rules_access(&self) -> Result<(), Error> {
        self.navidrome.check_rules_access().map_err(nd)
    }

    fn smart_list(&self, id: &str) -> Result<SmartList, Error> {
        self.navidrome.smart_list(id).map_err(nd)
    }

    fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error> {
        self.navidrome.create_smart(name, rules).map_err(nd)?;

        Ok(())
    }

    fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error> {
        self.navidrome.update_smart(id, name, rules).map_err(nd)
    }

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        self.navidrome.scrobble(id, kind).map_err(nd)
    }

    fn play_queue(&self) -> Result<Option<PlayQueue>, Error> {
        self.navidrome.play_queue().map_err(nd)
    }

    fn save_play_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error> {
        self.navidrome
            .save_play_queue(song_ids, current, position_s, device)
            .map_err(nd)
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

    fn company(&self, id: &str, count: usize) -> Result<Vec<Song>, Error> {
        // Navidrome asks its plugins (what is heard together); AudioMuse-AI by sound after.
        let listed = self.navidrome.similar_songs(id, count).map_err(nd);
        let by_sound = self.audiomuse.as_ref().map(|muse| {
            move || {
                let near = muse.similar(id, count).map_err(am)?;
                let ids: Vec<String> = near.into_iter().map(|near| near.id).collect();
                Ok(self.songs(&ids))
            }
        });

        or_by_sound(listed, by_sound)
    }

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        let ids = match self.muse()?.path(from, to, steps) {
            // No way is an answer, not a failure.
            Err(klang_audiomuse::Error::NoPath) => Vec::new(),
            Err(klang_audiomuse::Error::SameSong) => return Err(Error::SameSong),
            answer => answer.map_err(am)?,
        };
        Ok(self.songs(&ids))
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.muse()?.scores(ids).map_err(am)
    }

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        self.muse()?.transition(from, to).map_err(am)
    }

    fn history(&self, log: &Path) -> Result<Vec<YearShare>, String> {
        own_history(log)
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

/// `listed`, or what `by_sound` finds where that is empty or failed and there is one to ask.
fn or_by_sound(
    listed: Result<Vec<Song>, Error>,
    by_sound: Option<impl FnOnce() -> Result<Vec<Song>, Error>>,
) -> Result<Vec<Song>, Error> {
    let found = listed.as_ref().is_ok_and(|songs| !songs.is_empty());
    match by_sound {
        Some(by_sound) if !found => by_sound(),
        _ => listed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audiomuse_is_asked_only_where_navidrome_gives_nothing() {
        let one = |id: &str| {
            let song = Song {
                id: id.into(),
                ..Song::default()
            };
            Ok(vec![song])
        };
        let by_sound = || one("sound");

        assert_eq!(or_by_sound(one("listed"), Some(by_sound)), one("listed"));
        assert_eq!(or_by_sound(Ok(Vec::new()), Some(by_sound)), one("sound"));
        assert_eq!(
            or_by_sound(Err(Error::NotFound), Some(by_sound)),
            one("sound")
        );

        let none = None::<fn() -> Result<Vec<Song>, Error>>;
        assert_eq!(or_by_sound(Ok(Vec::new()), none), Ok(Vec::new()));
    }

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
