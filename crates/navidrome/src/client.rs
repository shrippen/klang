use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use klang_http::Agent;
use serde_json::Value;

use crate::auth;
use crate::error::{Error, Undelivered};
use crate::html;
use crate::http::{Reply, Request, Transport};
use crate::model::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark,
    Markable, PlayQueue, Playlist, Scrobble, Song,
};
use crate::wire::{
    self, RawAlbum, RawAlbumInfo, RawArtist, RawArtistInfo, RawInternetRadio, RawInternetRadios,
    RawLibraryGenre, RawLyrics, RawPlayQueue, RawPlaylist, RawSong, SonicMatch,
};
use klang_http::Arrival;

mod extensions;
mod native;
pub use native::{Consent, SignInFor};
mod report;

pub use native::{Scrobbled, SmartList};

const CALL_TIMEOUT: Duration = Duration::from_secs(15);
const SONIC_PATH: &str = "findSonicPath";
/// A plugin may take some 10 s to find a way: longer than other calls get.
const PATH_TIMEOUT: Duration = Duration::from_secs(25);
const HTTP_OK_FIRST: u16 = 200;
const HTTP_OK_LAST: u16 = 299;
const HTTP_UNAUTHORIZED: u16 = 401;
const HTTP_FORBIDDEN: u16 = 403;
const HTTP_NOT_FOUND: u16 = 404;
/// Largest answer of a call that is not a download.
const MAX_ANSWER: u64 = 16 * 1024 * 1024;
/// Bytes read from a download before they are written and reported.
const CHUNK_BYTES: usize = 64 * 1024;
/// Largest song and cover: a server that never ends must not fill the disk. Half a day of
/// lossless music is about 4 GB.
const MAX_SONG: u64 = 4 * 1024 * 1024 * 1024;
const BYTES_PER_GB: f64 = (1024 * 1024 * 1024) as f64;
const MAX_COVER: u64 = 32 * 1024 * 1024;
const REDACTED: &str = "***";
/// The parameter a server takes the program's name from.
const CLIENT_PARAM: &str = "c";
const MS_PER_S: f64 = 1000.0;

pub struct Config {
    pub url: String,
    pub user: String,
    pub password: String,
}

struct Inner {
    /// Address without trailing slash.
    base: String,
    user: String,
    password: String,
    transport: Box<dyn Transport>,
    /// For Navidrome's own API (`client/native.rs`): its sign-in, in memory only.
    agent: Agent,
    token: Mutex<Option<native::Session>>,
    /// Where the person said yes to a sign-in that others in the network can read, for
    /// each thing it is used for. Asked anew each time: a yes may be taken back any time.
    consent: OnceLock<native::Consent>,
}

#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
    /// The longest a JSON call may take, below `CALL_TIMEOUT`.
    limit: Option<Duration>,
}

/// How a call ends: a JSON answer, or a file as the body.
enum Kind {
    Json,
    File,
}

impl Client {
    pub fn new(config: &Config) -> Result<Client, Error> {
        Client::with_transport(config, Box::new(Agent::new()))
    }

    pub(crate) fn with_transport(
        config: &Config,
        transport: Box<dyn Transport>,
    ) -> Result<Client, Error> {
        Ok(Client {
            inner: Arc::new(Inner {
                base: klang_http::base(&config.url)?,
                user: config.user.clone(),
                password: config.password.clone(),
                transport,
                agent: Agent::new(),
                token: Mutex::new(None),
                consent: OnceLock::new(),
            }),
            limit: None,
        })
    }

    /// The same client, its lookups given up after `limit` at the latest.
    pub fn within(&self, limit: Duration) -> Client {
        Client {
            inner: self.inner.clone(),
            limit: Some(limit),
        }
    }

    pub fn ping(&self) -> Result<(), Error> {
        self.call("ping", &[]).map(|_| ())
    }

    /// The version the server names, e.g. "0.64.0 (abc)"; none if it names none.
    pub fn server_version(&self) -> Result<Option<String>, Error> {
        let answer = self.call("ping", &[])?;
        Ok(answer["serverVersion"].as_str().map(str::to_string))
    }

    pub fn song(&self, id: &str) -> Result<Song, Error> {
        let answer = self.call("getSong", &[("id", id.to_string())])?;
        let raw: Option<RawSong> = wire::field(&answer, "song")?;

        raw.map(Song::from).ok_or(Error::Malformed)
    }

    /// Songs, albums and artists, up to `limit` of each.
    pub fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        self.search3(query, limit, [0; 3])
    }

    /// Everything the server has, up to `size` each of songs, albums and artists from the
    /// places `from` (in that order) on: a search for nothing finds all.
    pub fn listing(&self, size: usize, from: [usize; 3]) -> Result<Hits, Error> {
        self.search3("", size, from)
    }

    /// How many songs the server holds; none if it does not say, or while it scans: its
    /// `count` is then how far the scan got (Navidrome 0.64, `scanner/controller.go`).
    pub fn song_count(&self) -> Result<Option<u64>, Error> {
        let answer = self.call("getScanStatus", &[])?;
        let status: Value = wire::field(&answer, "scanStatus")?;
        let scanning = status["scanning"].as_bool().unwrap_or_default();

        Ok(status["count"].as_u64().filter(|_| !scanning))
    }

    fn search3(&self, query: &str, limit: usize, from: [usize; 3]) -> Result<Hits, Error> {
        let [songs, albums, artists] = from;
        let mut params = vec![
            ("query", query.to_string()),
            ("songCount", limit.to_string()),
            ("albumCount", limit.to_string()),
            ("artistCount", limit.to_string()),
        ];
        let offsets = [
            ("songOffset", songs),
            ("albumOffset", albums),
            ("artistOffset", artists),
        ];
        let offsets = offsets.into_iter().filter(|(_, at)| *at > 0);
        params.extend(offsets.map(|(key, at)| (key, at.to_string())));
        let answer = self.call("search3", &params)?;

        hits_in(&answer, "searchResult3")
    }

    /// An artist with their albums.
    pub fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        let answer = self.call("getArtist", &[("id", id.to_string())])?;
        let raw: Option<RawArtist> = wire::field(&answer, "artist")?;

        raw.map(RawArtist::into_parts).ok_or(Error::Malformed)
    }

    /// Biography and similar artists; the server may fetch them from elsewhere, so it can
    /// be slow.
    pub fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error> {
        let answer = self.call("getArtistInfo2", &[("id", id.to_string())])?;
        let raw: RawArtistInfo = wire::field(&answer, "artistInfo2")?;

        Ok(ArtistInfo::from(raw))
    }

    /// The songs of the artist called `name` that are heard most, up to `count`.
    pub fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        let params = [("artist", name.to_string()), ("count", count.to_string())];
        let answer = self.call("getTopSongs", &params)?;

        songs_in(&answer, "topSongs")
    }

    /// Songs that go with the song `id`, as the server's agents see it; up to `count`.
    pub fn similar_songs(&self, id: &str, count: usize) -> Result<Vec<Song>, Error> {
        let params = [("id", id.to_string()), ("count", count.to_string())];
        let answer = self.call("getSimilarSongs2", &params)?;

        songs_in(&answer, "similarSongs2")
    }

    /// Songs on a way from `from` to `to`, by what the server's plugin goes by (sound,
    /// listening habits), up to `count`, both ends among them
    /// (OpenSubsonic `findSonicPath`; Navidrome needs a plugin for it).
    pub fn sonic_path(&self, from: &str, to: &str, count: usize) -> Result<Vec<Song>, Error> {
        let params = [
            ("startSongId", from.to_string()),
            ("endSongId", to.to_string()),
            ("count", count.to_string()),
        ];
        let answer = self.call(SONIC_PATH, &params)?;
        let matches: Vec<SonicMatch> = wire::field(&answer, "sonicMatch")?;

        Ok(matches
            .into_iter()
            .map(|one| Song::from(one.entry))
            .collect())
    }

    /// The playlists the person may see, smart ones too.
    pub fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        let answer = self.call("getPlaylists", &[])?;
        let list: Value = wire::field(&answer, "playlists")?;
        let raw: Vec<RawPlaylist> = wire::field(&list, "playlist")?;

        Ok(raw.into_iter().map(Playlist::from).collect())
    }

    /// The internet radio stations of the server.
    pub fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error> {
        let answer = self.call("getInternetRadioStations", &[])?;
        let list: RawInternetRadios = wire::field(&answer, "internetRadioStations")?;

        Ok(list
            .internet_radio_station
            .into_iter()
            .filter_map(RawInternetRadio::into_radio)
            .collect())
    }

    /// A playlist with its songs in order.
    pub fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        let answer = self.call("getPlaylist", &[("id", id.to_string())])?;
        let raw: Option<RawPlaylist> = wire::field(&answer, "playlist")?;

        raw.map(RawPlaylist::into_parts).ok_or(Error::Malformed)
    }

    /// A new playlist holding `song_ids`; the server's answer is the playlist.
    pub fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        let mut params = vec![("name", name.to_string())];
        params.extend(song_ids.iter().map(|id| ("songId", id.clone())));
        let answer = self.call("createPlaylist", &params)?;
        let raw: Option<RawPlaylist> = wire::field(&answer, "playlist")?;

        raw.map(|raw| raw.into_parts().0).ok_or(Error::Malformed)
    }

    /// Appends `song_ids` to the end of a playlist.
    pub fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        let mut params = vec![("playlistId", id.to_string())];
        params.extend(song_ids.iter().map(|id| ("songIdToAdd", id.clone())));

        self.call("updatePlaylist", &params).map(|_| ())
    }

    /// Renames a playlist.
    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        let params = [("playlistId", id.to_string()), ("name", name.to_string())];

        self.call("updatePlaylist", &params).map(|_| ())
    }

    /// Takes the songs at `indexes` (places in the list, from 0) out of a playlist.
    pub fn remove_from_playlist(&self, id: &str, indexes: &[usize]) -> Result<(), Error> {
        let mut params = vec![("playlistId", id.to_string())];
        params.extend(
            indexes
                .iter()
                .map(|at| ("songIndexToRemove", at.to_string())),
        );

        self.call("updatePlaylist", &params).map(|_| ())
    }

    /// Replaces the songs of a playlist by `song_ids`, in that order. Subsonic has no
    /// "move": `createPlaylist` with a `playlistId` overwrites the songs of that playlist
    /// (and keeps its name), which is how a new order is written.
    pub fn set_playlist_songs(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        let mut params = vec![("playlistId", id.to_string())];
        params.extend(song_ids.iter().map(|id| ("songId", id.clone())));

        self.call("createPlaylist", &params).map(|_| ())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        self.call("deletePlaylist", &[("id", id.to_string())])
            .map(|_| ())
    }

    /// The queue kept on the server, if there is one.
    pub fn play_queue(&self) -> Result<Option<PlayQueue>, Error> {
        let answer = self.call("getPlayQueue", &[])?;
        let raw: Option<RawPlayQueue> = wire::field(&answer, "playQueue")?;

        Ok(raw.map(PlayQueue::from))
    }

    /// Keeps `song_ids` on the server, standing at `current`. `device` is named as the one
    /// that saved it: `klang (device)`.
    pub fn save_play_queue(
        &self,
        song_ids: &[String],
        current: Option<&str>,
        position_s: f64,
        device: &str,
    ) -> Result<(), Error> {
        let position_ms = (position_s * MS_PER_S).round() as u64;
        let mut params = vec![
            (CLIENT_PARAM, auth::named(device)),
            ("position", position_ms.to_string()),
        ];
        params.extend(current.map(|id| ("current", id.to_string())));
        params.extend(song_ids.iter().map(|id| ("id", id.clone())));

        self.call("savePlayQueue", &params).map(|_| ())
    }

    pub fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        let answer = self.call("getRandomSongs", &[("size", count.to_string())])?;

        songs_in(&answer, "randomSongs")
    }

    /// Songs of the years `from` to `to`, both included, in random order.
    pub fn random_years(&self, count: usize, from: u32, to: u32) -> Result<Vec<Song>, Error> {
        let params = [
            ("size", count.to_string()),
            ("fromYear", from.to_string()),
            ("toYear", to.to_string()),
        ];
        let answer = self.call("getRandomSongs", &params)?;

        songs_in(&answer, "randomSongs")
    }

    pub fn albums(
        &self,
        order: AlbumOrder,
        count: usize,
        offset: usize,
    ) -> Result<Vec<Album>, Error> {
        let mut params = vec![
            ("type", order.wire().to_string()),
            ("size", count.to_string()),
            ("offset", offset.to_string()),
        ];
        params.extend(order.extra());
        let answer = self.call("getAlbumList2", &params)?;
        let list: Value = wire::field(&answer, "albumList2")?;
        let raw: Vec<RawAlbum> = wire::field(&list, "album")?;

        Ok(raw.into_iter().map(Album::from).collect())
    }

    /// The genres of the library, as the server counts them.
    pub fn genres(&self) -> Result<Vec<Genre>, Error> {
        let answer = self.call("getGenres", &[])?;
        let list: Value = wire::field(&answer, "genres")?;
        let raw: Vec<RawLibraryGenre> = wire::field(&list, "genre")?;

        Ok(raw.into_iter().map(Genre::from).collect())
    }

    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        let answer = self.call("getAlbum", &[("id", id.to_string())])?;
        let raw: Option<RawAlbum> = wire::field(&answer, "album")?;

        raw.map(RawAlbum::into_parts).ok_or(Error::Malformed)
    }

    /// The notes on an album as plain text, "" if the server has none; it may fetch them
    /// from elsewhere, so it can be slow.
    pub fn album_notes(&self, id: &str) -> Result<String, Error> {
        let answer = self.call("getAlbumInfo2", &[("id", id.to_string())])?;
        let raw: RawAlbumInfo = wire::field(&answer, "albumInfo")?;

        Ok(html::plain(&raw.notes))
    }

    pub fn starred(&self) -> Result<Vec<Song>, Error> {
        Ok(self.stars()?.songs)
    }

    /// The songs, albums and artists with a heart.
    pub fn stars(&self) -> Result<Hits, Error> {
        let answer = self.call("getStarred2", &[])?;

        hits_in(&answer, "starred2")
    }

    /// The words of a song: of several texts the first that is timed, with its words'
    /// times, translations and transcription where the server has them.
    pub fn lyrics(&self, id: &str) -> Result<Lyrics, Error> {
        // A server without songLyrics version 2 ignores `enhanced`.
        let params = [("id", id.to_string()), ("enhanced", "true".to_string())];
        let answer = self.call("getLyricsBySongId", &params)?;
        let list: Value = wire::field(&answer, "lyricsList")?;
        let raw: Vec<RawLyrics> = wire::field(&list, "structuredLyrics")?;

        Ok(wire::best_lyrics(raw))
    }

    /// The file as `delivery` says, written straight into `to` so a player can read it
    /// while it grows. `progress` gets the bytes written so far after every chunk. A
    /// failed download may leave a part of the file: the caller removes it.
    pub fn download_to(
        &self,
        id: &str,
        delivery: Delivery,
        to: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), Error> {
        let mut body = self.fetch(id, delivery)?;
        fill(&mut body, to, MAX_SONG, progress)
    }

    /// The cover picture scaled to `size_px`, saved through a part file.
    pub fn cover(&self, id: &str, size_px: u32, to: &Path) -> Result<(), Error> {
        let params = [("id", id.to_string()), ("size", size_px.to_string())];
        let reply = self.send("getCoverArt", &params, Kind::File);
        let reply = reply.map_err(Error::from);

        self.store(reply.map(|reply| reply.body), to)
    }

    /// Saves a body at `to` through a part file and an atomic rename.
    fn store(&self, body: Result<Box<dyn Read + Send>, Error>, to: &Path) -> Result<(), Error> {
        let part = part_path(to)?;
        let result = body.and_then(|mut body| fill(&mut body, &part, MAX_COVER, &mut |_| {}));
        if let Err(error) = result {
            let _ = fs::remove_file(&part);
            return Err(error);
        }

        fs::rename(&part, to).map_err(|error| {
            let _ = fs::remove_file(&part);
            Error::from(error)
        })
    }

    /// Counts a play of song `id` heard at `at` (Unix seconds): one told later keeps its
    /// time.
    pub fn scrobble_at(&self, id: &str, at: i64) -> Result<(), Undelivered> {
        let params = [
            ("id", id.to_string()),
            ("submission", "true".to_string()),
            ("time", ((at as f64 * MS_PER_S) as i64).to_string()),
        ];

        self.attempt("scrobble", &params).map(|_| ())
    }

    pub fn scrobble(&self, id: &str, kind: Scrobble) -> Result<(), Error> {
        let submission = match kind {
            Scrobble::NowPlaying => "false",
            Scrobble::Played => "true",
        };
        let params = [
            ("id", id.to_string()),
            ("submission", submission.to_string()),
        ];

        self.call("scrobble", &params).map(|_| ())
    }

    /// A heart or stars on a song, an album or an artist.
    pub fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        let star_key = match what {
            Markable::Song => "id",
            Markable::Album => "albumId",
            Markable::Artist => "artistId",
        };
        let id = id.to_string();

        let answer = match mark {
            Mark::Starred => self.call("star", &[(star_key, id)]),
            Mark::Unstarred => self.call("unstar", &[(star_key, id)]),
            Mark::Rated(stars) => {
                self.call("setRating", &[("id", id), ("rating", stars.to_string())])
            }
        };

        answer.map(|_| ())
    }

    /// The original: `download`, or `stream?format=raw` for a server without it. A
    /// transcode: `stream` with `format` and `maxBitRate`.
    fn fetch(&self, id: &str, delivery: Delivery) -> Result<Box<dyn Read + Send>, Error> {
        if let Delivery::Transcoded { codec, max_kbps } = delivery {
            let params = [
                ("id", id.to_string()),
                ("format", codec.name().to_string()),
                ("maxBitRate", max_kbps.to_string()),
            ];

            let reply = self.send("stream", &params, Kind::File)?;

            return Ok(reply.body);
        }

        let params = [("id", id.to_string())];
        let first = self.send("download", &params, Kind::File);
        let first = first.map_err(Error::from);
        let fallback = [("id", id.to_string()), ("format", "raw".to_string())];

        let reply = match first {
            Err(Error::Status(_) | Error::NotFound | Error::Server { .. }) => self
                .send("stream", &fallback, Kind::File)
                .map_err(Error::from),
            other => other,
        };

        reply.map(|reply| reply.body)
    }

    /// A call whose answer is JSON; the `subsonic-response` object.
    fn call(&self, endpoint: &str, params: &[(&str, String)]) -> Result<Value, Error> {
        Ok(self.attempt(endpoint, params)?)
    }

    /// As `call`, saying of a failure whether the server may have got it.
    fn attempt(&self, endpoint: &str, params: &[(&str, String)]) -> Result<Value, Undelivered> {
        let reply = self.send(endpoint, params, Kind::Json)?;
        let mut body = Vec::new();
        reply
            .body
            .take(MAX_ANSWER)
            .read_to_end(&mut body)
            .map_err(|_| Error::Unreachable)?;

        Ok(wire::response(&body).map_err(|error| self.scrub(error))?)
    }

    /// Sends one request and checks its status. A file call that gets JSON or
    /// text back got an error document: that is read as one.
    fn send(
        &self,
        endpoint: &str,
        params: &[(&str, String)],
        kind: Kind,
    ) -> Result<Reply, Undelivered> {
        let inner = &self.inner;
        let mut form = auth::params(&inner.user, &inner.password, &auth::salt());
        // A call that names the program itself does so in place of the plain name.
        if params.iter().any(|(key, _)| *key == CLIENT_PARAM) {
            form.retain(|(key, _)| key != CLIENT_PARAM);
        }
        form.extend(
            params
                .iter()
                .map(|(key, value)| (key.to_string(), value.clone())),
        );
        let timeout = match kind {
            Kind::Json => {
                let longest = match endpoint {
                    SONIC_PATH => PATH_TIMEOUT,
                    _ => CALL_TIMEOUT,
                };
                Some(longest.min(self.limit.unwrap_or(longest)))
            }
            Kind::File => None,
        };
        let request = Request {
            url: format!("{}/rest/{endpoint}", inner.base),
            form,
            timeout,
        };
        let reply = inner.transport.send(&request)?;

        match reply.status {
            HTTP_UNAUTHORIZED | HTTP_FORBIDDEN => return Err(Error::Auth.into()),
            // No handler ran, or a proxy whose server is down: nothing was done. An item
            // the server does not have is code 70 in a good answer.
            HTTP_NOT_FOUND => {
                return Err(Undelivered {
                    error: Error::NotFound,
                    arrival: Arrival::Never,
                });
            }
            HTTP_OK_FIRST..=HTTP_OK_LAST => {}
            status => return Err(Error::Status(status).into()),
        }

        match kind {
            Kind::File if is_document(&reply.content_type) => {
                let mut body = Vec::new();
                let document = reply.body.take(MAX_ANSWER).read_to_end(&mut body);
                document.map_err(Error::from)?;
                // An "ok" document instead of a file is no file either.
                let error = wire::response(&body).err().map(|error| self.scrub(error));
                Err(error.unwrap_or(Error::Malformed).into())
            }
            _ => Ok(reply),
        }
    }

    /// Removes secrets a server may echo in a message.
    fn scrub(&self, error: Error) -> Error {
        let Error::Server { code, message } = error else {
            return error;
        };
        let secrets = [&self.inner.password, &self.inner.user];
        let message = secrets
            .into_iter()
            .filter(|secret| !secret.is_empty())
            .fold(message, |text, secret| {
                text.replace(secret.as_str(), REDACTED)
            });

        Error::Server { code, message }
    }
}

/// Songs under `result[song]`, as search3, getRandomSongs and getStarred2 put them.
fn songs_in(answer: &Value, key: &str) -> Result<Vec<Song>, Error> {
    let result: Value = wire::field(answer, key)?;
    let raw: Vec<RawSong> = wire::field(&result, "song")?;

    Ok(raw.into_iter().map(Song::from).collect())
}

/// Songs, albums and artists under `result`, as search3 and getStarred2 put them.
fn hits_in(answer: &Value, key: &str) -> Result<Hits, Error> {
    let found: Value = wire::field(answer, key)?;
    let albums: Vec<RawAlbum> = wire::field(&found, "album")?;
    let artists: Vec<RawArtist> = wire::field(&found, "artist")?;

    Ok(Hits {
        songs: songs_in(answer, key)?,
        albums: albums.into_iter().map(Album::from).collect(),
        artists: artists.into_iter().map(Artist::from).collect(),
    })
}

fn is_document(content_type: &str) -> bool {
    ["json", "xml", "text"]
        .iter()
        .any(|kind| content_type.contains(kind))
}

/// `.name.<process>-<n>.part` beside `to`, on the same file system so the rename is
/// atomic, and its own for every download so two never write into one file.
fn part_path(to: &Path) -> Result<std::path::PathBuf, Error> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let name = to
        .file_name()
        .ok_or_else(|| Error::Io("no file name".to_string()))?;
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut part = std::ffi::OsString::from(".");
    part.push(name);
    part.push(format!(".{}-{n}.part", std::process::id()));

    Ok(to.with_file_name(part))
}

/// `body` into the file `to`, chunk by chunk, told to `progress`. Longer than `most` bytes is
/// an error.
fn fill(
    body: &mut dyn Read,
    to: &Path,
    most: u64,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    let mut file = File::create(to)?;
    let mut chunk = vec![0u8; CHUNK_BYTES];
    let mut total = 0u64;

    loop {
        let read = body.read(&mut chunk)?;
        if read == 0 {
            return Ok(());
        }
        total += read as u64;
        if total > most {
            let gb = most as f64 / BYTES_PER_GB;
            return Err(Error::Io(format!("it is larger than {gb:.2} GB")));
        }
        file.write_all(&chunk[..read])?;
        file.flush()?;
        progress(total);
    }
}

#[cfg(test)]
mod part_tests {
    use super::*;

    #[test]
    fn two_downloads_of_one_file_write_apart() {
        // Two writers in one `.part` would truncate each other's bytes.
        let to = Path::new("/cache/a.flac");
        let (one, two) = (part_path(to).unwrap(), part_path(to).unwrap());
        assert_ne!(one, two);
        assert_eq!(
            one.parent(),
            to.parent(),
            "the rename must stay on one file system"
        );
    }

    #[test]
    fn a_body_that_never_ends_is_cut_off() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("a.flac");
        let most = 3 * CHUNK_BYTES as u64;

        // The bound itself still fits.
        let whole = fill(&mut std::io::repeat(1).take(most), &to, most, &mut |_| {});
        assert_eq!(whole, Ok(()));
        let endless = fill(&mut std::io::repeat(1), &to, most, &mut |_| {});
        assert_eq!(endless, Err(Error::Io("it is larger than 0.00 GB".into())));
        assert!(fs::metadata(&to).unwrap().len() <= most);
    }
}
