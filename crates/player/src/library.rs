//! The music behind every mode: Navidrome for songs and files, AudioMuse-AI for what
//! sounds like what. Files are downloaded once and kept in the cache.
//!
//! ```text
//!  Library ──▶ dyn Source   (`source.rs`: the servers, or the demo with feature "demo")
//!          └─▶ why not      (servers not usable: what needs one fails with that)
//! ```

mod cuts;
mod playqueue;
mod radios;
mod smart;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use klang_audiomuse::{Neighbour, Score};
use klang_engine::Growing;
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, InternetRadio, Lyrics, Mark,
    Markable, Playback, Playlist, Scrobble, Song,
};
use klang_radiobrowser::{Directory as RadioDirectory, Station as RadioStation};
use klang_smartmix::SongBeats;

use crate::cache::AudioCache;
use crate::catalog::{self, Sound, flow};
use crate::core::Wish;
use crate::favourites::{self, Favourites, KeptStation};
use crate::grid;
use crate::history::{self, Heard, Listen, YearShare};
use crate::keep;
use crate::kept;
use crate::later::{Later, Noted};
use crate::lookback::{self, LookBack};
use crate::mixer::may_join;
use crate::namelist::{self, Names};
use crate::names::safe;
use crate::radio_order::{self, RadioOrder, Shelf};
use crate::settings::Settings;
use crate::source::Search;
use crate::source::{Servers, Source, own_history};
use crate::waveform;

use crate::SettingsCell;
pub use radios::RadioAge;
use radios::Radios;
pub use smart::RulesPage;

const GB: f64 = 1024.0 * 1024.0 * 1024.0;
const COVER_CACHE_BYTES: u64 = 200 * 1024 * 1024;
const COVER_SUFFIX: &str = "cover";
/// The longest a search waits for the server when klang has hits of its own.
const OWN_HITS_WAIT: Duration = Duration::from_millis(1500);
/// The names are not asked for while the first music starts.
const NAMES_WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Navidrome(String),
    /// The server has no such item (a deleted album, say).
    NotFound,
    AudioMuse(String),
    /// AudioMuse-AI keeps both ends of a way as one song (copies of a recording).
    SameSong,
    /// AudioMuse-AI is not set up.
    NoAudioMuse,
    Cache(String),
    /// A playlist is not as the person saw it (an edit went by a stale place).
    PlaylistChanged,
    /// The person has not said yes to asking Radio Browser.
    RadioNotAllowed,
    /// The internet radios of the world cannot be had, neither new nor kept.
    Radio(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Navidrome(why) => write!(f, "Navidrome: {why}"),
            Error::NotFound => write!(f, "Navidrome: no such item"),
            Error::AudioMuse(why) => write!(f, "AudioMuse-AI: {why}"),
            Error::SameSong => write!(f, "AudioMuse-AI takes both ends for one song"),
            Error::NoAudioMuse => write!(f, "AudioMuse-AI is not set up"),
            Error::Cache(why) => write!(f, "cache: {why}"),
            Error::PlaylistChanged => write!(f, "the playlist changed; reloaded"),
            Error::RadioNotAllowed => write!(f, "asking Radio Browser is not allowed"),
            Error::Radio(why) => write!(f, "internet radios: {why}"),
        }
    }
}

impl std::error::Error for Error {}

/// Cheap to clone; every clone talks to the same servers and cache.
#[derive(Clone)]
pub struct Library {
    /// Where songs come from, or why there is nowhere.
    source: Result<Arc<dyn Source>, Error>,
    audio: AudioCache,
    covers: AudioCache,
    waves: Arc<PathBuf>,
    grids: Arc<PathBuf>,
    history: Arc<PathBuf>,
    later: Arc<Later>,
    favourites: Arc<Favourites>,
    radio_order: Arc<RadioOrder>,
    radios: Arc<Radios>,
    /// The names of everything, to search in (`namelist.rs`).
    names: Arc<Names>,
    /// How files are fetched from now on; shared by every clone.
    delivery: Arc<Mutex<Delivery>>,
    /// The delivery each song was last fetched with: its file is looked up under that key
    /// even after a switch.
    fetched: Arc<Mutex<HashMap<String, Delivery>>>,
}

impl Library {
    /// Servers that are not set up or not valid give a library that fails every ask with
    /// that reason; only the cache folder can make this fail.
    pub fn open(settings: &Settings, cache: &Path, history: PathBuf) -> Result<Library, Error> {
        let source = Servers::open(settings).map(|servers| Arc::new(servers) as Arc<dyn Source>);

        let cache_bytes = (settings.cache.audio_gb * GB) as u64;
        let library = Library::with(source, cache, cache_bytes, history)?;
        library.set_delivery(settings.transcode.delivery());

        Ok(library)
    }

    /// The made-up library of the demo world in `world` (world.json); nothing leaves this
    /// machine, and nothing is written outside `cache`.
    #[cfg(feature = "demo")]
    pub fn demo(world: &Path, cache: &Path) -> Result<Library, Error> {
        let demo = crate::demo::Demo::load(world).map_err(Error::Cache)?;
        let mut library = Library::with(
            Ok(Arc::new(demo)),
            cache,
            u64::MAX,
            cache.join("history.yaml"),
        )?;
        library.radios = Arc::new(Radios::new(
            Box::new(|_| Ok(crate::demo::radios())),
            radios::file(cache),
        ));
        // The demo's names are here, and its world may have changed since a kept list.
        library.names.forget();
        library.names.renew(library.source()?, &|| true);

        Ok(library)
    }

    fn with(
        source: Result<Arc<dyn Source>, Error>,
        cache: &Path,
        cache_bytes: u64,
        history: PathBuf,
    ) -> Result<Library, Error> {
        let audio_dir = cache.join("audio");
        std::fs::create_dir_all(&audio_dir).map_err(|e| Error::Cache(e.to_string()))?;
        let cover_dir = cache.join("covers");
        std::fs::create_dir_all(&cover_dir).map_err(|e| Error::Cache(e.to_string()))?;
        let wave_dir = kept::folder(cache, "waves", waveform::VERSION);
        let grid_dir = kept::folder(cache, "grids", grid::VERSION);
        let owner = source.as_ref().ok().and_then(|source| source.owner());
        Ok(Library {
            names: Arc::new(Names::new(cache, owner)),
            source,
            audio: AudioCache::new(audio_dir, cache_bytes),
            covers: AudioCache::new(cover_dir, COVER_CACHE_BYTES),
            waves: Arc::new(wave_dir),
            grids: Arc::new(grid_dir),
            later: Arc::new(Later::open(history.with_file_name(keep::LATER_FILE))),
            favourites: Arc::new(Favourites::open(history.with_file_name(favourites::FILE))),
            radio_order: Arc::new(RadioOrder::open(history.with_file_name(radio_order::FILE))),
            history: Arc::new(history),
            radios: Arc::new(Radios::browser(radios::file(cache))),
            delivery: Arc::default(),
            fetched: Arc::default(),
        })
    }

    /// The source, or why there is none.
    fn source(&self) -> Result<&dyn Source, Error> {
        self.source.as_deref().map_err(Error::clone)
    }

    /// Fetches the names of everything in the background and keeps them up to date.
    pub(crate) fn keep_names(&self) {
        if let Ok(source) = &self.source {
            Names::keep(&self.names, source.clone(), NAMES_WAIT);
        }
    }

    /// How songs fetched from now on come from the server; files already kept stay.
    pub(crate) fn set_delivery(&self, delivery: Delivery) {
        *self.delivery.lock().unwrap_or_else(PoisonError::into_inner) = delivery;
    }

    fn delivery(&self) -> Delivery {
        *self.delivery.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The delivery now, and noted as the one of song `id`.
    fn note_fetch(&self, id: &str) -> Delivery {
        let delivery = self.delivery();
        self.fetched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.to_string(), delivery);

        delivery
    }

    /// How song `id` came from the server.
    pub(crate) fn delivered(&self, id: &str) -> Delivery {
        self.delivery_of(id)
    }

    /// What song `id` was fetched with; the delivery now if it never was.
    fn delivery_of(&self, id: &str) -> Delivery {
        let fetched = self.fetched.lock().unwrap_or_else(PoisonError::into_inner);

        fetched.get(id).copied().unwrap_or_else(|| self.delivery())
    }

    pub fn has_audiomuse(&self) -> bool {
        self.source().is_ok_and(|source| source.has_audiomuse())
    }

    pub fn song(&self, id: &str) -> Result<Song, Error> {
        let song = self.source()?.song(id)?;
        self.names.saw_songs(std::slice::from_ref(&song));

        Ok(song)
    }

    /// Songs, albums and artists, up to `limit` of each, best first: klang's own search over
    /// the names it keeps (typos, half words, any order), with what the server finds beyond
    /// that. Without the names, the server's search alone. Blocking.
    pub fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        let source = self.source()?;
        let Some(own) = self.names.find(query, limit) else {
            return source.search(query, limit);
        };

        let found = !own.songs.is_empty() || !own.albums.is_empty() || !own.artists.is_empty();
        let answer = match found {
            true => source.search_within(query, limit, OWN_HITS_WAIT),
            false => source.search(query, limit),
        };
        match answer {
            Ok(server) => {
                self.names.saw_songs(&server.songs);
                self.names.saw_albums(&server.albums);
                self.names.saw_artists(&server.artists);
                Ok(namelist::merge(query, own, server, limit))
            }
            Err(why) if found => {
                log::debug!("search without the server: {why}");
                Ok(own)
            }
            Err(why) => Err(why),
        }
    }

    /// What klang finds in the names it keeps, without asking any server: nothing without
    /// them. Blocking while the kept file is read.
    pub fn search_own(&self, query: &str, limit: usize) -> Hits {
        self.names.find(query, limit).unwrap_or_default()
    }

    pub fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        let songs = self.source()?.random(count)?;
        self.names.saw_songs(&songs);

        Ok(songs)
    }

    pub fn albums(
        &self,
        order: AlbumOrder,
        count: usize,
        offset: usize,
    ) -> Result<Vec<Album>, Error> {
        let albums = self.source()?.albums(order, count, offset)?;
        self.names.saw_albums(&albums);

        Ok(albums)
    }

    /// The genres with their album counts, for filtering `albums`.
    pub fn genres(&self) -> Result<Vec<Genre>, Error> {
        self.source()?.genres()
    }

    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        let (album, songs) = self.source()?.album(id)?;
        self.names.saw_albums(std::slice::from_ref(&album));
        self.names.saw_songs(&songs);

        Ok((album, songs))
    }

    pub fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        let (artist, albums) = self.source()?.artist(id)?;
        self.names.saw_artists(std::slice::from_ref(&artist));
        self.names.saw_albums(&albums);

        Ok((artist, albums))
    }

    /// The notes on an album as plain text, "" if there are none.
    pub fn album_notes(&self, id: &str) -> Result<String, Error> {
        self.source()?.album_notes(id)
    }

    /// An artist's biography and similar artists.
    pub fn artist_info(&self, id: &str) -> Result<ArtistInfo, Error> {
        self.source()?.artist_info(id)
    }

    /// The songs of the artist called `name` heard most, up to `count`.
    pub fn top_songs(&self, name: &str, count: usize) -> Result<Vec<Song>, Error> {
        let songs = self.source()?.top_songs(name, count)?;
        self.names.saw_songs(&songs);

        Ok(songs)
    }

    /// The internet radios of the world, put into places (Radio Browser). Only with the
    /// yes in `settings`; asks Radio Browser at most once a week and keeps what came.
    /// Takes long the first time and about a second after: call it from a background
    /// thread and keep the result.
    pub fn radio_directory(
        &self,
        settings: &SettingsCell,
        age: RadioAge,
    ) -> Result<RadioDirectory, Error> {
        let allowed = || settings.get().radio_browser;
        if !allowed() {
            return Err(Error::RadioNotAllowed);
        }

        let records = self.radios.records(age, &allowed)?;
        Ok(RadioDirectory::arrange(records))
    }

    /// The stations of the world's radios the person keeps: in their order, else newest
    /// first.
    pub fn kept_stations(&self) -> Vec<KeptStation> {
        let mut kept = self.favourites.kept();
        self.radio_order
            .sort(Shelf::Kept, &mut kept, |station| &station.id);
        kept
    }

    /// Keeps the person's order of the kept stations, by the ids they are kept under.
    pub fn order_kept(&self, ids: &[String]) -> Result<(), String> {
        self.radio_order.set(Shelf::Kept, ids)
    }

    /// Keeps the person's order of the server's internet radios.
    pub fn order_radios(&self, ids: &[String]) -> Result<(), String> {
        self.radio_order.set(Shelf::Server, ids)
    }

    /// Keeps a station of `list`, at its place there; those kept before are brought up to it.
    /// An error: the file was not written.
    pub fn keep_station(
        &self,
        station: &RadioStation,
        list: &RadioDirectory,
    ) -> Result<(), String> {
        self.favourites.keep(station, list)
    }

    /// Drops the station kept under `id`; `list`, where there is one, says what else it is.
    pub fn drop_station(&self, id: &str, list: Option<&RadioDirectory>) -> Result<(), String> {
        self.favourites.forget(id, list)
    }

    /// The internet radio stations of the server, in the person's order.
    pub fn internet_radios(&self) -> Result<Vec<InternetRadio>, Error> {
        let mut radios = self.source()?.internet_radios()?;
        self.radio_order
            .sort(Shelf::Server, &mut radios, |radio| &radio.id);
        Ok(radios)
    }

    /// The person's playlists, smart ones too.
    pub fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        self.source()?.playlists()
    }

    /// A playlist with its songs in order.
    pub fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        let (list, songs) = self.source()?.playlist(id)?;
        self.names.saw_songs(&songs);

        Ok((list, songs))
    }

    /// Makes a playlist of `song_ids`. The library keeps no playlist cache, so the next
    /// `playlists` call sees it.
    pub fn create_playlist(&self, name: &str, song_ids: &[String]) -> Result<Playlist, Error> {
        self.source()?.create_playlist(name, song_ids)
    }

    /// Appends `song_ids` to a playlist.
    pub fn add_to_playlist(&self, id: &str, song_ids: &[String]) -> Result<(), Error> {
        self.source()?.add_to_playlist(id, song_ids)
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> Result<(), Error> {
        self.source()?.rename_playlist(id, name)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), Error> {
        self.source()?.delete_playlist(id)
    }

    /// Takes the song `song_id` at place `index` (from 0) out of a playlist. Refused with
    /// `PlaylistChanged` if the list no longer has that song there.
    pub fn remove_from_playlist(&self, id: &str, index: usize, song_id: &str) -> Result<(), Error> {
        self.ids_with(id, index, song_id)?;

        self.source()?.remove_from_playlist(id, index)
    }

    /// Moves the song `song_id` at place `from` to place `to` of a playlist (as the list
    /// stands after the move). Reads the list first: the server has no move. Refused as
    /// `remove_from_playlist` is.
    pub fn move_in_playlist(
        &self,
        id: &str,
        from: usize,
        to: usize,
        song_id: &str,
    ) -> Result<(), Error> {
        let mut ids = self.ids_with(id, from, song_id)?;
        if to >= ids.len() {
            return Err(Error::NotFound);
        }
        let moved = ids.remove(from);
        ids.insert(to, moved);

        self.source()?.set_playlist_songs(id, &ids)
    }

    /// The song ids of a playlist, if `song_id` is at place `at`.
    fn ids_with(&self, id: &str, at: usize, song_id: &str) -> Result<Vec<String>, Error> {
        let (_, songs) = self.source()?.playlist(id)?;
        let ids: Vec<String> = songs.into_iter().map(|song| song.id).collect();
        if ids.get(at).map(String::as_str) != Some(song_id) {
            return Err(Error::PlaylistChanged);
        }

        Ok(ids)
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
        let source = self.source()?;
        // The playback reports say what plays; this would add a second entry at 0:00.
        if kind == Scrobble::NowPlaying && source.reports_playback().unwrap_or(false) {
            return Ok(());
        }
        source.scrobble(id, kind)
    }

    /// Where a song of `device` is, if the server takes that.
    pub(crate) fn report_playback(&self, playback: &Playback, device: &str) -> Result<(), Error> {
        let source = self.source()?;
        if !source.reports_playback()? {
            return Ok(());
        }
        source.report_playback(playback, device)
    }

    /// A heart or stars on a song or an album, as the person set them.
    pub fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        self.source()?.mark(what, id, mark)?;
        self.names.marked(what, id, mark);

        Ok(())
    }

    /// The words of a song; no lines if the server has none.
    pub fn lyrics(&self, id: &str) -> Result<Lyrics, Error> {
        self.source()?.lyrics(id)
    }

    /// Songs that sound like `id`, nearest first.
    pub fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        self.source()?.similar(id, count)
    }

    /// Songs for the DJ to choose a guest from; none where `wish` asks for one between two
    /// songs of an album that belong together.
    pub(crate) fn company(
        &self,
        wish: &Wish,
        day: i64,
        until: Instant,
        wanted: &dyn Fn() -> bool,
    ) -> Result<Vec<Song>, Error> {
        let source = self.source()?;
        let search = Search {
            wish,
            day,
            until,
            wanted,
        };
        let listed = |album: &str| source.listed(album, &search);
        if search.left().is_none() || may_join(&wish.like, &wish.after, listed) {
            return Ok(Vec::new());
        }

        source.company(&search)
    }

    /// Songs that match a description, e.g. "rain on a tin roof".
    pub fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.source()?.describe(text, count)
    }

    /// Stepping stones from one song to another, ending on `to`; none: there is no way.
    pub fn path(&self, from: &str, to: &str, steps: usize) -> Result<Vec<Song>, Error> {
        self.source()?.path(from, to, steps)
    }

    /// Tempo, energy, key, moods and genres as AudioMuse-AI hears them.
    pub fn scores(&self, ids: &[String]) -> Result<Vec<Score>, Error> {
        self.source()?.scores(ids)
    }

    /// Up to `count` songs placed by how they sound. Blocking: one score request per song.
    pub fn catalog(&self, count: usize) -> Result<Vec<Sound>, Error> {
        self.sounds(self.random(count)?)
    }

    /// `catalog` with `song` among them: its place holds beside the others'.
    pub fn catalog_with(&self, count: usize, song: Song) -> Result<Vec<Sound>, Error> {
        let mut songs = self.random(count)?;
        songs.retain(|other| other.id != song.id);
        songs.push(song);
        self.sounds(songs)
    }

    /// `songs` placed by how they sound; songs AudioMuse-AI does not know are left out.
    /// Blocking: one score request per song.
    pub fn sounds(&self, songs: Vec<Song>) -> Result<Vec<Sound>, Error> {
        let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
        let scores = self.scores(&ids)?;
        Ok(catalog::from_scores(songs, &scores))
    }

    /// `songs` in an order where each leads well into the next: the first stays first, those
    /// AudioMuse-AI does not know or fails to score keep their order at the end. None if it
    /// knows none, or once `wanted` says no. Fails after a few scores in a row that fail, or
    /// if every one asked did. Blocking: one score request per song.
    pub fn smoothed(
        &self,
        songs: Vec<Song>,
        wanted: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<Song>>, Error> {
        let ask = |id: &str| self.scores(&[id.to_string()]);
        let scores = flow::gather(&songs, wanted, ask)?;
        Ok(scores.map(|scores| flow::order(songs, &scores)))
    }

    /// Hours heard per year and album, from klang's own log (and the demo's past).
    pub fn history(&self) -> Result<Vec<YearShare>, String> {
        // klang's own log is read without a server too.
        match self.source() {
            Ok(source) => source.history(&self.history),
            Err(_) => own_history(&self.history),
        }
    }

    /// The history with each album and its songs, best first. Blocking: one request per
    /// album heard.
    pub fn heard(&self) -> Result<Vec<Heard>, String> {
        Ok(history::heard(self.history()?, |id| self.album(id)))
    }

    /// What was heard from `from` up to `to` (Unix seconds), with the `named` best
    /// songs, artists and albums. Blocking: one request per album of those; 0 asks none.
    pub fn look_back(&self, from: i64, to: i64, named: usize) -> Result<LookBack, String> {
        let tally = lookback::tally(&self.listens()?, from, to);
        lookback::resolve(tally, named, |id| self.album(id)).map_err(|why| why.to_string())
    }

    /// For "On this day": the `named` longest heard albums of each of `spans` (`from`, `to`),
    /// no songs or artists. A span without one is left out.
    pub fn on_days(&self, spans: &[(i64, i64)], named: usize) -> Result<Vec<LookBack>, String> {
        let log = self.listens()?;
        let tallies = spans.iter();
        let tallies = tallies.map(|&(from, to)| lookback::tally(&log, from, to));
        let days = lookback::resolve_albums(tallies.collect(), named, |id| self.album(id))
            .map_err(|why| why.to_string())?;
        Ok(days
            .into_iter()
            .filter(|day| !day.albums.is_empty())
            .collect())
    }

    /// klang's own log, read without a server too (its titles are not).
    fn listens(&self) -> Result<Vec<Listen>, String> {
        match self.source().ok().and_then(|source| source.made_past()) {
            Some(log) => Ok(log),
            None => history::read(&self.history),
        }
    }

    /// Puts an album aside to hear later, on `day`; newest first.
    pub fn note_later(&self, album_id: &str, day: i64) -> Result<(), String> {
        self.later.note(album_id, day)
    }

    pub fn unnote_later(&self, album_id: &str) -> Result<(), String> {
        self.later.unnote(album_id)
    }

    /// The albums put aside, newest first.
    pub fn noted_later(&self) -> Vec<Noted> {
        self.later.noted()
    }

    /// The albums put aside, newest first; one the server no longer has is left out.
    /// Blocking: one request per album.
    pub fn later_albums(&self) -> Result<Vec<Album>, Error> {
        let mut albums = Vec::new();
        for noted in self.later.noted() {
            match self.album(&noted.album_id) {
                Ok((album, _)) => albums.push(album),
                Err(Error::NotFound) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(albums)
    }

    /// A song of `album_id` was heard for `seconds`: a real part takes the album off the list.
    pub(crate) fn heard_later(&self, album_id: &str, seconds: f64) {
        self.later.heard(album_id, seconds);
    }

    pub(crate) fn history_file(&self) -> &Path {
        &self.history
    }

    pub(crate) fn server_plan(
        &self,
        from: &str,
        to: &str,
    ) -> Result<klang_audiomuse::ServerPlan, Error> {
        self.source()?.plan(from, to)
    }

    /// The local file of `song`, downloading it first if needed. Blocking; asked for the
    /// same song at once, it downloads once and the others wait.
    pub fn fetch(&self, song: &Song) -> Result<PathBuf, Error> {
        let delivery = self.note_fetch(&song.id);
        let (key, suffix) = file_name(&song.id, &song.suffix, delivery);

        self.audio.get(&key, &suffix, |path| {
            self.source()?.download(song, delivery, path, &mut |_| {})
        })
    }

    /// The loudness of `song` over its length, `waveform::POINTS` values from 0 to 1. Kept
    /// on disk; else the whole file is fetched (a download that runs is joined, not made
    /// twice) and analysed. Blocking.
    pub fn waveform(&self, song: &Song) -> Result<Vec<f32>, Error> {
        if let Some(points) = waveform::read(&self.waves, &song.id) {
            return Ok(points);
        }

        let path = self.fetch(song)?;
        let points = klang_engine::envelope(&path, waveform::POINTS)
            .map_err(|why| Error::Cache(why.to_string()))?;
        Ok(waveform::write(&self.waves, &song.id, &points))
    }

    /// The bar grid of `song`, `None` when there is none worth trusting. That verdict and a
    /// grid are kept on disk; else the whole file is fetched as for `waveform` and analysed.
    /// Blocking.
    pub fn grid(&self, song: &Song) -> Result<Option<SongBeats>, Error> {
        if grid::too_long(song) {
            return Ok(None);
        }
        if let Some(kept) = grid::read(&self.grids, &song.id) {
            return Ok(kept.result().ok());
        }

        let path = self.fetch(song)?;
        let kept = grid::analyse(song, &path).map_err(Error::Cache)?;
        grid::write(&self.grids, &song.id, &kept);
        Ok(kept.result().ok())
    }

    /// As `fetch`, for a song to play now. `ready` is called once: right after the download
    /// has begun with the path and a handle on the growing file, or with `None` once the
    /// file is whole (it was there, or another caller made it). The call returns when the
    /// file is complete or the download failed; the handle says so too.
    pub fn fetch_early(
        &self,
        song: &Song,
        ready: impl FnOnce(PathBuf, Option<Growing>),
    ) -> Result<PathBuf, Error> {
        let growing = Growing::new();
        let mut ready = Some(ready);
        let delivery = self.note_fetch(&song.id);
        let (key, suffix) = file_name(&song.id, &song.suffix, delivery);
        let result = self.audio.get(&key, &suffix, |path| {
            self.source()?.download(song, delivery, path, &mut |bytes| {
                growing.grew(bytes);
                if let Some(ready) = ready.take() {
                    ready(path.to_path_buf(), Some(growing.clone()));
                }
            })
        });

        match (&result, ready) {
            // Never reported (or not made here): whole already.
            (Ok(path), Some(ready)) => ready(path.clone(), None),
            (Ok(_), None) => growing.done(),
            (Err(why), None) => growing.failed(why.to_string()),
            (Err(_), Some(_)) => {}
        }

        result
    }

    /// The whole local file of `song`, once a download of it that runs has ended; `None` if
    /// it is not there (or broke off). Never starts a download.
    pub(crate) fn wait_whole(&self, song: &Song) -> Option<PathBuf> {
        let (key, suffix) = file_name(&song.id, &song.suffix, self.delivery_of(&song.id));

        self.audio.find(&key, &suffix)
    }

    /// The local picture `id` (a song's or album's `cover`) at `size` pixels, downloading it
    /// first if needed. Blocking; asked for the same picture at once, it downloads once and
    /// the others wait.
    pub fn cover(&self, id: &str, size: u32) -> Result<PathBuf, Error> {
        let key = cover_key(id, size);
        self.covers.get(&key, COVER_SUFFIX, |path| {
            self.source()?.cover(id, size, path)
        })
    }

    /// The local picture if it is on disk already; never downloads, never waits.
    pub fn cover_on_disk(&self, id: &str, size: u32) -> Option<PathBuf> {
        self.covers.peek(&cover_key(id, size), COVER_SUFFIX)
    }

    /// Drops the local file of song `id` (it would not play); the next fetch downloads it
    /// again. Blocking while that song is being downloaded.
    pub fn forget(&self, id: &str) {
        let (key, _) = file_name(id, "", self.delivery_of(id));
        self.audio.forget(&key);
    }
}

/// Cache key and file ending of a song: a transcode has its own, so it is never mistaken
/// for the original (`abc` as flac, `abc~opus128` as opus).
/// Id and ending come from the server, so both are made safe.
fn file_name(id: &str, suffix: &str, delivery: Delivery) -> (String, String) {
    let id = safe(id);
    match delivery {
        Delivery::Original => (id, safe(suffix)),
        Delivery::Transcoded { codec, max_kbps } => (
            format!("{id}~{}{max_kbps}", codec.name()),
            codec.name().to_string(),
        ),
    }
}

/// The file name of a cover.
fn cover_key(id: &str, size: u32) -> String {
    format!("{}-{size}", safe(id))
}

#[cfg(test)]
mod tests;

#[cfg(all(test, feature = "demo"))]
mod stream_tests;

#[cfg(test)]
mod no_server_tests;

#[cfg(test)]
mod find_tests;

#[cfg(test)]
mod report_tests;
