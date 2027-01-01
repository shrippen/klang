//! Where songs and their sound data come from: the servers, or (feature "demo") a made-up
//! world.
//!
//! ```text
//!  Library ──▶ dyn Source ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!                         └─▶ Demo (feature "demo")                  for screenshots
//! ```

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Consent, Delivery, Genre, Hits, InternetRadio, Lyrics,
    Mark, Markable, PlayQueue, Playback, Playlist, Rules, Scrobble, Scrobbled, SignInFor,
    SmartList, Song,
};

mod company;

use crate::connect;
use crate::history::{Listen, YearShare};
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

/// Why a play was not told, or its list not read.
#[derive(Debug)]
pub(crate) enum Miss {
    /// No usable answer: not reachable, too late, the server failed.
    Away(String),
    /// Surely did nothing: never reached the server, or it is not there to answer.
    Unsent(String),
    /// The sign-in was not accepted.
    Refused(String),
    /// Asking again changes nothing: the server has no such song.
    Lost(String),
}

impl From<klang_navidrome::Error> for Miss {
    fn from(error: klang_navidrome::Error) -> Miss {
        use klang_navidrome::Error as Nd;
        let why = error.to_string();
        match error {
            Nd::Auth => Miss::Refused(why),
            Nd::NotFound => Miss::Lost(why),
            // Anything else may be over tomorrow: a proxy, a limit, a full disk.
            _ => Miss::Away(why),
        }
    }
}

impl From<klang_navidrome::Undelivered> for Miss {
    fn from(failed: klang_navidrome::Undelivered) -> Miss {
        match failed.arrival {
            klang_navidrome::Arrival::Never => Miss::Unsent(failed.error.to_string()),
            klang_navidrome::Arrival::Maybe => failed.error.into(),
        }
    }
}

/// What the server's list says of a play that may have arrived.
#[derive(Debug)]
pub(crate) enum Listed {
    Yes,
    No,
    /// This server cannot ever say.
    Untold,
    /// The list fails while the server answers; the text says why.
    Broken(String),
}

/// Why the calls for the names brought nothing.
#[derive(Debug)]
pub(crate) enum NoNames {
    /// The sign-in was refused: asking again could lock the account.
    Refused,
    Failed(String),
}

impl From<klang_navidrome::Error> for NoNames {
    fn from(error: klang_navidrome::Error) -> NoNames {
        match error {
            klang_navidrome::Error::Auth => NoNames::Refused,
            other => NoNames::Failed(other.to_string()),
        }
    }
}

pub(crate) use company::Search;

/// What `Library` asks of its songs' origin. Blocking.
pub(crate) trait Source: Send + Sync {
    fn has_audiomuse(&self) -> bool;

    fn song(&self, id: &str) -> Result<Song, Error>;

    /// The songs of many ids, in any order; an id without a song is left out. A server
    /// that can takes them in one request.
    fn songs_by_id(&self, ids: &[&str]) -> Result<Vec<Song>, Error> {
        let mut songs = Vec::new();
        for id in ids {
            match self.song(id) {
                Ok(song) => songs.push(song),
                Err(Error::NotFound) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(songs)
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error>;

    /// As `search`, given up after `wait` at the latest.
    fn search_within(&self, query: &str, limit: usize, _wait: Duration) -> Result<Hits, Error> {
        self.search(query, limit)
    }

    /// Whose names `listing` gives (server and user); none: there is nothing to list.
    fn owner(&self) -> Option<String> {
        None
    }

    /// Everything there is, up to `size` each of songs, albums and artists from the places
    /// `from` on.
    fn listing(&self, _size: usize, _from: [usize; 3]) -> Result<Hits, NoNames> {
        Ok(Hits::default())
    }

    /// Everything with a heart, if the source keeps hearts beyond its records.
    fn stars(&self) -> Result<Option<Hits>, NoNames> {
        Ok(None)
    }

    /// How many songs there are, if the server can say it now.
    fn song_count(&self) -> Result<Option<u64>, NoNames> {
        Ok(None)
    }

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

    /// Where the person allows a readable sign-in; asked before each.
    fn follow_consent(&self, _consent: Consent) {}

    /// The server a sign-in for `purpose` would send the password to readable, without a yes to that.
    fn login_needs_yes(&self, _purpose: SignInFor) -> Result<Option<String>, Error> {
        Ok(None)
    }

    /// The plays the server counted from `from` to `to` (Unix seconds). `NotFound`: it does
    /// not tell them (Navidrome before 0.64).
    fn scrobbled(&self, from: i64, to: i64) -> Result<Vec<Scrobbled>, Error>;

    /// `scrobbled` without its first `start` plays, in the order counted. Once `wanted`
    /// says no the answer may not be whole.
    fn scrobbled_since(
        &self,
        from: i64,
        to: i64,
        start: usize,
        _wanted: &dyn Fn() -> bool,
    ) -> Result<Vec<Scrobbled>, Error> {
        Ok(self.scrobbled(from, to)?.into_iter().skip(start).collect())
    }

    /// When the oldest play the server counted was; none: it lists none.
    fn oldest_play(&self) -> Result<Option<i64>, Error> {
        let plays = self.scrobbled(0, i64::MAX)?;
        Ok(plays.iter().map(|play| play.at).min())
    }

    /// The version the server names; none if it names none.
    fn server_version(&self) -> Result<Option<String>, Error> {
        Ok(None)
    }

    /// Fails if smart playlists cannot be written (no sign-in).
    fn check_rules_access(&self) -> Result<(), Error>;

    /// A playlist's name and rules.
    fn smart_list(&self, id: &str) -> Result<SmartList, Error>;

    fn create_smart(&self, name: &str, rules: &Rules) -> Result<(), Error>;

    fn update_smart(&self, id: &str, name: &str, rules: &Rules) -> Result<(), Error>;

    fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error>;

    /// Counts a play heard at `at` (Unix seconds).
    fn scrobble_at(&self, id: &str, at: i64) -> Result<(), Miss>;

    /// Whether the server has the play of `id` at `at`. Fails only where the server as a
    /// whole does not answer.
    fn counted(&self, id: &str, at: i64) -> Result<Listed, Miss>;

    /// Whether the server takes [`Source::report_playback`].
    fn reports_playback(&self) -> Result<bool, Error> {
        Ok(false)
    }
    /// Where a song of `device` is, for the server's "now playing" list.
    fn report_playback(&self, _playback: &Playback, _device: &str) -> Result<(), Error> {
        Ok(())
    }
    fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error>;

    fn lyrics(&self, id: &str) -> Result<Lyrics, Error>;

    fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error>;

    fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error>;

    /// Songs for the DJ's wish; none if no server knows any.
    fn company(&self, search: &Search) -> Result<Vec<Song>, Error>;

    /// The songs of the album `id` in their order, for `search`; none if they do not come.
    fn listed(&self, id: &str, _search: &Search) -> Option<Vec<Song>> {
        self.album(id).ok().map(|(_, songs)| songs)
    }

    fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error>;

    /// Up to `count` songs on a way by listening habits, as Navidrome's plugin finds it;
    /// none: there is no way.
    fn habit_path(&self, _from: &str, _to: &str, _count: usize) -> Result<Vec<Song>, Error> {
        Ok(Vec::new())
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error>;

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error>;

    /// Hours heard per year and album in place of what the logs add up to: only the demo
    /// has them.
    fn made_history(&self) -> Option<Vec<YearShare>> {
        None
    }

    /// A past to look back on in place of klang's own log: only the demo has one.
    fn made_past(&self) -> Option<Vec<Listen>> {
        None
    }

    /// The log that goes with made-up plays, in place of klang's own, to say which a radio
    /// chose: only the demo has one.
    fn made_diary(&self) -> Option<Vec<Listen>> {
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
    /// Address and user.
    owner: String,
    /// Whether Navidrome takes playback reports, once it said so or not.
    reports: OnceLock<bool>,
}

impl Servers {
    pub(crate) fn open(settings: &Settings) -> Result<Servers, Error> {
        let navidrome = connect::navidrome_client(settings).map_err(nd)?;
        let audiomuse = connect::audiomuse_client(settings).map_err(am)?;
        let url = settings.navidrome.url.trim().trim_end_matches('/');
        Ok(Servers {
            navidrome,
            audiomuse,
            owner: format!("{url}\n{}", settings.navidrome.user),
            reports: OnceLock::new(),
        })
    }

    fn looked_up(&self, id: &str, at: i64) -> Result<Listed, klang_navidrome::Error> {
        if self.navidrome.login_needs_yes(SignInFor::Plays)?.is_some() {
            return Err(klang_navidrome::Error::PlainLogin);
        }
        let plays = self.navidrome.scrobbled(at, at)?;
        if plays.iter().any(|play| play.song_id == id && play.at == at) {
            return Ok(Listed::Yes);
        }
        // An empty list may be a history switched off: it proves nothing.
        Ok(match self.navidrome.has_scrobbles()? {
            true => Listed::No,
            false => Listed::Untold,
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

    fn songs_by_id(&self, ids: &[&str]) -> Result<Vec<Song>, Error> {
        self.navidrome.songs_by_id(ids).map_err(nd)
    }

    fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        self.navidrome.search(query, limit).map_err(nd)
    }

    fn search_within(&self, query: &str, limit: usize, wait: Duration) -> Result<Hits, Error> {
        let navidrome = self.navidrome.within(wait);
        navidrome.search(query, limit).map_err(nd)
    }

    fn owner(&self) -> Option<String> {
        Some(self.owner.clone())
    }

    fn listing(&self, size: usize, from: [usize; 3]) -> Result<Hits, NoNames> {
        Ok(self.navidrome.listing(size, from)?)
    }

    fn stars(&self) -> Result<Option<Hits>, NoNames> {
        Ok(Some(self.navidrome.stars()?))
    }

    fn song_count(&self) -> Result<Option<u64>, NoNames> {
        Ok(self.navidrome.song_count()?)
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

    fn follow_consent(&self, consent: Consent) {
        self.navidrome.follow_consent(consent);
    }

    fn login_needs_yes(&self, purpose: SignInFor) -> Result<Option<String>, Error> {
        self.navidrome.login_needs_yes(purpose).map_err(nd)
    }

    fn scrobbled(&self, from: i64, to: i64) -> Result<Vec<Scrobbled>, Error> {
        self.navidrome.scrobbled(from, to).map_err(nd)
    }

    fn scrobbled_since(
        &self,
        from: i64,
        to: i64,
        start: usize,
        wanted: &dyn Fn() -> bool,
    ) -> Result<Vec<Scrobbled>, Error> {
        let plays = self.navidrome.scrobbled_since(from, to, start, wanted);
        plays.map_err(nd)
    }

    fn oldest_play(&self) -> Result<Option<i64>, Error> {
        self.navidrome.oldest_scrobble().map_err(nd)
    }

    fn server_version(&self) -> Result<Option<String>, Error> {
        self.navidrome.server_version().map_err(nd)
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

    fn scrobble_at(&self, id: &str, at: i64) -> Result<(), Miss> {
        Ok(self.navidrome.scrobble_at(id, at)?)
    }

    fn counted(&self, id: &str, at: i64) -> Result<Listed, Miss> {
        use klang_navidrome::Error as Nd;
        let why = match self.looked_up(id, at) {
            Ok(listed) => return Ok(listed),
            Err(why) => why,
        };

        // Whether only the list fails, or the server as a whole: then nothing is learnt, and
        // a proxy's 404 is not taken for an old server.
        match self.navidrome.ping() {
            Ok(()) => {}
            Err(Nd::Auth) => return Err(Miss::Refused(Nd::Auth.to_string())),
            Err(down) => return Err(Miss::Unsent(down.to_string())),
        }
        Ok(match why {
            // Navidrome before 0.64, or its way /api closed.
            Nd::NotFound | Nd::NoLogin | Nd::PlainLogin | Nd::LedAway => Listed::Untold,
            _ => Listed::Broken(why.to_string()),
        })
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

    fn reports_playback(&self) -> Result<bool, Error> {
        if let Some(&reports) = self.reports.get() {
            return Ok(reports);
        }
        // No answer is asked again the next time.
        let reports = self.navidrome.reports_playback().map_err(nd)?;
        Ok(*self.reports.get_or_init(|| reports))
    }

    fn report_playback(&self, playback: &Playback, device: &str) -> Result<(), Error> {
        self.navidrome.report_playback(playback, device).map_err(nd)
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

    fn company(&self, search: &Search) -> Result<Vec<Song>, Error> {
        self.brought(search)
    }

    fn listed(&self, id: &str, search: &Search) -> Option<Vec<Song>> {
        let album = self.navidrome.within(search.left()?).album(id);
        album.ok().map(|(_, songs)| songs)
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

    fn habit_path(&self, from: &str, to: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.navidrome.sonic_path(from, to, count).map_err(nd)
    }

    fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.muse()?.scores(ids).map_err(am)
    }

    fn plan(&self, from: &str, to: &str) -> Result<klang_audiomuse::ServerPlan, Error> {
        self.muse()?.transition(from, to).map_err(am)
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

#[cfg(test)]
mod tests;
