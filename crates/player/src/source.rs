//! Where songs and their sound data come from: the servers, or (feature "demo") a made-up
//! world.
//!
//! ```text
//!  Library ──▶ dyn Source ──▶ Servers { Navidrome, AudioMuse-AI? }   the real thing
//!                         └─▶ Demo (feature "demo")                  for screenshots
//! ```

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use klang_audiomuse::{Neighbour, Score};
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark,
    Markable, PlayQueue, Playback, Playlist, Rules, Scrobble, SmartList, Song,
};

use crate::connect;
use crate::core::Taste;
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

/// Songs the DJ chooses a guest from.
const COMPANY: usize = 50;
/// Songs AudioMuse-AI named that are asked of Navidrome, one by one.
const LOOKUPS: usize = 10;

/// The DJ's question to the servers.
pub(crate) struct Search<'a> {
    /// The song the guest is to go with.
    pub(crate) like: &'a str,
    /// In days since 1970.
    pub(crate) day: i64,
    pub(crate) taste: &'a Taste,
    /// No request goes on after this.
    pub(crate) until: Instant,
    /// Whether the answer is still wanted.
    pub(crate) wanted: &'a dyn Fn() -> bool,
}

impl Search<'_> {
    /// The time left for the next request; none once unwanted or too late.
    pub(crate) fn left(&self) -> Option<Duration> {
        let left = self.until.saturating_duration_since(Instant::now());
        (!left.is_zero() && (self.wanted)()).then_some(left)
    }

    /// Songs to ask for.
    #[cfg(feature = "demo")]
    pub(crate) fn most(&self) -> usize {
        COMPANY
    }

    pub(crate) fn fits(&self, song: &Song) -> bool {
        self.taste.why(song, self.day).is_some()
    }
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

    /// Songs that go well with the one of `search`; none if no server knows any.
    fn company(&self, search: &Search) -> Result<Vec<Song>, Error>;

    /// The songs of the album `id` in their order, for `search`; none if they do not come.
    fn listed(&self, id: &str, _search: &Search) -> Option<Vec<Song>> {
        self.album(id).ok().map(|(_, songs)| songs)
    }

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
    /// Whether Navidrome takes playback reports, once it said so or not.
    reports: OnceLock<bool>,
}

impl Servers {
    pub(crate) fn open(settings: &Settings) -> Result<Servers, Error> {
        let navidrome = connect::navidrome_client(settings).map_err(nd)?;
        let audiomuse = connect::audiomuse_client(settings).map_err(am)?;
        Ok(Servers {
            navidrome,
            audiomuse,
            reports: OnceLock::new(),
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

    /// Navidrome asks its plugins (what is heard together); AudioMuse-AI by sound where
    /// that holds nothing fit. Both together within the search's time.
    fn company(&self, search: &Search) -> Result<Vec<Song>, Error> {
        let Some(left) = search.left() else {
            return Ok(Vec::new());
        };
        let asked = self.navidrome.within(left);
        let listed = asked.similar_songs(search.like, COMPANY).map_err(nd);
        let fit = |songs: &Vec<Song>| songs.iter().any(|song| search.fits(song));
        if listed.as_ref().is_ok_and(fit) {
            return listed;
        }
        let (Some(muse), Some(left)) = (self.audiomuse.as_ref(), search.left()) else {
            return listed;
        };

        let near = muse
            .within(left)
            .similar(search.like, COMPANY)
            .map_err(am)?;
        // Each song is a request of its own: none for those already known, and only a few.
        let new = near.iter().filter(|near| !search.taste.knows(&near.id));
        let mut found = Vec::new();
        for near in new.take(LOOKUPS) {
            let Some(left) = search.left() else {
                break;
            };
            found.extend(self.navidrome.within(left).song(&near.id).ok());
        }

        Ok(found)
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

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

    /// Navidrome and AudioMuse-AI on this machine. Navidrome's similar songs are one rated
    /// one star (`fit` false) or one never heard; AudioMuse-AI names "s0" to "s49". Every
    /// answer waits `delay`. Gives the address and what was asked.
    fn servers(fit: bool, delay: Duration) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let asked = seen.clone();

        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let asked = asked.clone();
                std::thread::spawn(move || answer(socket, fit, delay, &asked));
            }
        });

        (address, seen)
    }

    fn answer(mut socket: TcpStream, fit: bool, delay: Duration, asked: &Mutex<Vec<String>>) {
        let mut from = BufReader::new(&socket);
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let mut length = 0;
        for header in from.by_ref().lines().map(Result::unwrap) {
            if header.is_empty() {
                break;
            }
            let header = header.to_ascii_lowercase();
            if let Some(value) = header.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
        }
        let mut form = vec![0; length];
        from.read_exact(&mut form).unwrap();
        let form = String::from_utf8(form).unwrap();
        let id = form.split('&').find_map(|part| part.strip_prefix("id="));

        let path = line
            .split([' ', '?'])
            .nth(1)
            .unwrap_or_default()
            .to_string();
        asked
            .lock()
            .unwrap()
            .push(format!("{path} {}", id.unwrap_or("")));
        let rating = if fit { 0 } else { 1 };
        let body = match path.as_str() {
            "/api/similar_tracks" => {
                let near = (0..50).map(|n| format!(r#"{{"item_id":"s{n}","distance":0.1}}"#));
                format!("[{}]", near.collect::<Vec<_>>().join(","))
            }
            "/rest/getSimilarSongs2" => format!(
                r#"{{"subsonic-response":{{"status":"ok","similarSongs2":{{"song":[{{"id":"n","userRating":{rating}}}]}}}}}}"#
            ),
            _ => format!(
                r#"{{"subsonic-response":{{"status":"ok","song":{{"id":"{}"}}}}}}"#,
                id.unwrap_or("")
            ),
        };

        std::thread::sleep(delay);
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{body}",
            body.len()
        );
        // The asker may have given up.
        let _ = socket.write_all(reply.as_bytes());
    }

    fn opened(address: &str) -> Servers {
        let mut settings = Settings::default();
        settings.navidrome.url = address.into();
        settings.audiomuse.url = address.into();
        Servers::open(&settings).unwrap()
    }

    /// The ids of the songs for the DJ, asked with `time` to spare.
    fn company(
        address: &str,
        taste: &Taste,
        time: Duration,
        wanted: &dyn Fn() -> bool,
    ) -> Vec<String> {
        let search = Search {
            like: "like",
            day: 21_000,
            taste,
            until: Instant::now() + time,
            wanted,
        };
        let songs = opened(address).company(&search).unwrap_or_default();
        songs.into_iter().map(|song| song.id).collect()
    }

    const PLENTY: Duration = Duration::from_secs(10);

    fn count(asked: &Mutex<Vec<String>>, path: &str) -> usize {
        let asked = asked.lock().unwrap();
        asked.iter().filter(|one| one.starts_with(path)).count()
    }

    #[test]
    fn audiomuse_is_asked_where_navidrome_holds_nothing_fit() {
        let (address, asked) = servers(true, Duration::ZERO);
        let found = company(&address, &Taste::default(), PLENTY, &|| true);
        assert_eq!(found, ["n"]);
        assert_eq!(count(&asked, "/api/"), 0);

        let (address, asked) = servers(false, Duration::ZERO);
        let found = company(&address, &Taste::default(), PLENTY, &|| true);
        assert_eq!(found.first().map(String::as_str), Some("s0"));
        assert_eq!(count(&asked, "/api/"), 1);
    }

    #[test]
    fn only_a_few_songs_are_looked_up_and_none_known() {
        let (address, asked) = servers(false, Duration::ZERO);
        let found = company(&address, &Taste::knowing(&["s0", "s1"]), PLENTY, &|| true);

        assert_eq!(found.len(), 10);
        assert_eq!(found[0], "s2");
        assert_eq!(count(&asked, "/rest/getSong "), 10);
    }

    #[test]
    fn the_time_limit_holds_for_both_servers_together() {
        let (address, asked) = servers(false, Duration::from_secs(5));
        let start = Instant::now();
        company(
            &address,
            &Taste::default(),
            Duration::from_millis(500),
            &|| true,
        );

        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(count(&asked, "/api/"), 0);
    }

    #[test]
    fn a_question_no_longer_wanted_is_not_carried_on() {
        let (address, asked) = servers(false, Duration::ZERO);
        let calls = Cell::new(0);
        // Wanted for the first request only.
        let once = || {
            calls.set(calls.get() + 1);
            calls.get() == 1
        };
        company(&address, &Taste::default(), PLENTY, &once);

        assert_eq!(asked.lock().unwrap().len(), 1, "{asked:?}");
    }
}
