//! The music behind every mode: Navidrome for songs and files, AudioMuse-AI for what
//! sounds like what. Files are downloaded once and kept in the cache.
//!
//! ```text
//!  Library ──▶ dyn Source   (`source.rs`: the servers, or the demo with feature "demo")
//!          └─▶ why not      (servers not usable: what needs one fails with that)
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use klang_audiomuse::{Neighbour, Score};
use klang_engine::Growing;
use klang_navidrome::{
    Album, AlbumOrder, Artist, ArtistInfo, Delivery, Genre, Hits, Lyrics, Mark, Markable, Playlist,
    Scrobble, Song,
};
use klang_smartmix::SongBeats;

use crate::cache::AudioCache;
use crate::catalog::{self, Sound};
use crate::grid;
use crate::history::{self, Heard, YearShare};
use crate::keep;
use crate::later::{Later, Noted};
use crate::lookback::{self, LookBack};
use crate::names::safe;
use crate::settings::Settings;
use crate::source::{Servers, Source, own_history};
use crate::waveform;

const GB: f64 = 1024.0 * 1024.0 * 1024.0;
const COVER_CACHE_BYTES: u64 = 200 * 1024 * 1024;
const COVER_SUFFIX: &str = "cover";

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Navidrome(String),
    /// The server has no such item (a deleted album, say).
    NotFound,
    AudioMuse(String),
    /// AudioMuse-AI is not set up.
    NoAudioMuse,
    Cache(String),
    /// A playlist is not as the person saw it (an edit went by a stale place).
    PlaylistChanged,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Navidrome(why) => write!(f, "Navidrome: {why}"),
            Error::NotFound => write!(f, "Navidrome: no such item"),
            Error::AudioMuse(why) => write!(f, "AudioMuse-AI: {why}"),
            Error::NoAudioMuse => write!(f, "AudioMuse-AI is not set up"),
            Error::Cache(why) => write!(f, "cache: {why}"),
            Error::PlaylistChanged => write!(f, "the playlist changed; reloaded"),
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
        Library::with(
            Ok(Arc::new(demo)),
            cache,
            u64::MAX,
            cache.join("history.yaml"),
        )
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
        let wave_dir = cache.join("waves");
        // Without the folder waveforms are just not kept.
        let _ = std::fs::create_dir_all(&wave_dir);
        let grid_dir = cache.join("grids");
        // Without the folder grids are just not kept.
        let _ = std::fs::create_dir_all(&grid_dir);
        Ok(Library {
            source,
            audio: AudioCache::new(audio_dir, cache_bytes),
            covers: AudioCache::new(cover_dir, COVER_CACHE_BYTES),
            waves: Arc::new(wave_dir),
            grids: Arc::new(grid_dir),
            later: Arc::new(Later::open(history.with_file_name(keep::LATER_FILE))),
            history: Arc::new(history),
            delivery: Arc::default(),
            fetched: Arc::default(),
        })
    }

    /// The source, or why there is none.
    fn source(&self) -> Result<&dyn Source, Error> {
        self.source.as_deref().map_err(Error::clone)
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

    /// What song `id` was fetched with; the delivery now if it never was.
    fn delivery_of(&self, id: &str) -> Delivery {
        let fetched = self.fetched.lock().unwrap_or_else(PoisonError::into_inner);

        fetched.get(id).copied().unwrap_or_else(|| self.delivery())
    }

    pub fn has_audiomuse(&self) -> bool {
        self.source().is_ok_and(|source| source.has_audiomuse())
    }

    pub fn song(&self, id: &str) -> Result<Song, Error> {
        self.source()?.song(id)
    }

    /// Songs, albums and artists, up to `limit` of each.
    pub fn search(&self, query: &str, limit: usize) -> Result<Hits, Error> {
        self.source()?.search(query, limit)
    }

    pub fn random(&self, count: usize) -> Result<Vec<Song>, Error> {
        self.source()?.random(count)
    }

    pub fn albums(
        &self,
        order: AlbumOrder,
        count: usize,
        offset: usize,
    ) -> Result<Vec<Album>, Error> {
        self.source()?.albums(order, count, offset)
    }

    /// The genres with their album counts, for filtering `albums`.
    pub fn genres(&self) -> Result<Vec<Genre>, Error> {
        self.source()?.genres()
    }

    pub fn album(&self, id: &str) -> Result<(Album, Vec<Song>), Error> {
        self.source()?.album(id)
    }

    pub fn artist(&self, id: &str) -> Result<(Artist, Vec<Album>), Error> {
        self.source()?.artist(id)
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
        self.source()?.top_songs(name, count)
    }

    /// The person's playlists, smart ones too.
    pub fn playlists(&self) -> Result<Vec<Playlist>, Error> {
        self.source()?.playlists()
    }

    /// A playlist with its songs in order.
    pub fn playlist(&self, id: &str) -> Result<(Playlist, Vec<Song>), Error> {
        self.source()?.playlist(id)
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
        self.source()?.scrobble(id, kind)
    }

    /// A heart or stars on a song or an album, as the person set them.
    pub fn mark(&self, what: Markable, id: &str, mark: Mark) -> Result<(), Error> {
        self.source()?.mark(what, id, mark)
    }

    /// The words of a song; no lines if the server has none.
    pub fn lyrics(&self, id: &str) -> Result<Lyrics, Error> {
        self.source()?.lyrics(id)
    }

    /// Songs that sound like `id`, nearest first.
    pub fn similar(&self, id: &str, count: usize) -> Result<Vec<Neighbour>, Error> {
        self.source()?.similar(id, count)
    }

    /// Songs that match a description, e.g. "rain on a tin roof".
    pub fn describe(&self, text: &str, count: usize) -> Result<Vec<Song>, Error> {
        self.source()?.describe(text, count)
    }

    /// Stepping stones from one song to another, ending on `to`.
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
        // klang's own log is read without a server too; its titles are not.
        let made = self.source().ok().and_then(|source| source.made_past());
        let log = match made {
            Some(log) => log,
            None => history::read(&self.history)?,
        };
        let tally = lookback::tally(&log, from, to);
        lookback::resolve(tally, named, |id| self.album(id)).map_err(|why| why.to_string())
    }

    /// Puts an album aside to hear later, on `day`; newest first.
    pub fn note_later(&self, album_id: &str, day: i64) {
        self.later.note(album_id, day);
    }

    pub fn unnote_later(&self, album_id: &str) {
        self.later.unnote(album_id);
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
            return Ok(kept.beats());
        }

        let path = self.fetch(song)?;
        let kept = grid::analyse(song, &path).map_err(Error::Cache)?;
        grid::write(&self.grids, &song.id, &kept);
        Ok(kept.beats())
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
mod tests {
    use super::*;

    #[test]
    fn a_cover_id_cannot_leave_its_folder() {
        for id in [
            "../../etc/passwd",
            "..",
            "a/b",
            "a\\b",
            ".hidden",
            "",
            "a\0b",
        ] {
            let key = cover_key(id, 300);
            assert!(!key.contains(['/', '\\', '.', '\0']), "{id:?} -> {key}");
            let dir = Path::new("/cache/covers");
            let path = dir.join(format!("{key}.{COVER_SUFFIX}"));
            assert_eq!(path.parent(), Some(dir), "{id:?} -> {path:?}");
        }
    }

    /// Id and ending both come from the server: neither leaves the folder.
    #[test]
    fn a_song_cannot_leave_its_folder() {
        let opus = Delivery::Transcoded {
            codec: klang_navidrome::Codec::Opus,
            max_kbps: 128,
        };
        let songs = [
            ("../../etc/x", "flac"),
            ("a/b", "flac"),
            ("..", "flac"),
            ("", "/../../x"),
            ("a", "flac/../../x"),
            ("a", "../x"),
        ];
        let dir = Path::new("/cache/audio");
        for (id, suffix) in songs {
            for delivery in [Delivery::Original, opus] {
                let (key, ending) = file_name(id, suffix, delivery);
                let name = format!("{key}.{ending}");
                let inside = !name.contains(['/', '\\']) && dir.join(&name).parent() == Some(dir);
                assert!(inside, "{id:?} {suffix:?} -> {name}");
            }
        }
    }

    #[test]
    fn a_transcode_has_its_own_key_and_ending() {
        let opus = Delivery::Transcoded {
            codec: klang_navidrome::Codec::Opus,
            max_kbps: 128,
        };
        let mp3 = Delivery::Transcoded {
            codec: klang_navidrome::Codec::Mp3,
            max_kbps: 128,
        };
        let names = [
            file_name("a", "flac", Delivery::Original),
            file_name("a", "flac", opus),
            file_name("a", "flac", mp3),
            file_name(
                "a",
                "flac",
                Delivery::Transcoded {
                    codec: klang_navidrome::Codec::Opus,
                    max_kbps: 192,
                },
            ),
        ];
        for (index, name) in names.iter().enumerate() {
            assert!(!names[..index].contains(name), "{name:?} twice");
        }
        assert_eq!(names[0], ("a".to_string(), "flac".to_string()));
    }

    /// After a switch of the delivery, fetching a song gives a file of the new kind, not the
    /// one fetched before.
    #[cfg(feature = "demo")]
    #[test]
    fn switching_does_not_serve_the_other_kinds_file() {
        let world = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../demo/world.json"
        ));
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("klang-delivery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let library = Library::demo(world, &dir).unwrap();
        let song = library.random(1).unwrap().remove(0);

        let original = library.fetch(&song).unwrap();
        library.set_delivery(Delivery::Transcoded {
            codec: klang_navidrome::Codec::Opus,
            max_kbps: 128,
        });
        let opus = library.fetch(&song).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_ne!(original, opus);
        assert_eq!(opus.extension().and_then(|e| e.to_str()), Some("opus"));
    }

    /// A song is looked up and dropped under the key it was fetched with, not under the
    /// delivery set since.
    #[cfg(feature = "demo")]
    #[test]
    fn a_fetched_song_keeps_its_key_over_a_switch() {
        let world = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../demo/world.json"
        ));
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("klang-keeps-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let library = Library::demo(world, &dir).unwrap();
        let song = library.random(1).unwrap().remove(0);

        let original = library.fetch(&song).unwrap();
        library.set_delivery(Delivery::Transcoded {
            codec: klang_navidrome::Codec::Opus,
            max_kbps: 128,
        });
        let found = library.wait_whole(&song);
        library.forget(&song.id);
        let gone = !original.exists();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(found, Some(original));
        assert!(gone, "forget removed the file that was fetched");
    }

    #[test]
    fn different_ids_and_sizes_have_different_names() {
        let keys = [
            cover_key("a-1", 5),
            cover_key("a", 15),
            cover_key("a%2F", 5),
            cover_key("a/", 5),
            cover_key("a-1", 50),
        ];
        let mut sorted = keys.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "{keys:?}");
    }

    /// Eight askers of one cover get one file; the cover of another size is another file.
    #[cfg(feature = "demo")]
    #[test]
    fn a_cover_is_made_once_per_size() {
        let world = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../demo/world.json"
        ));
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("klang-covers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let library = Library::demo(world, &dir).unwrap();

        let paths: Vec<PathBuf> = std::thread::scope(|scope| {
            let asks: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| library.cover("harbour-lights", 64).unwrap()))
                .collect();
            asks.into_iter().map(|ask| ask.join().unwrap()).collect()
        });
        let other = library.cover("harbour-lights", 128).unwrap();
        let missing = library.cover("../nope", 64);
        let files = std::fs::read_dir(dir.join("covers")).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(paths.iter().all(|path| *path == paths[0]));
        assert_ne!(other, paths[0]);
        assert!(missing.is_err());
        assert_eq!(files, 2, "one file per size, no part files left");
    }

    /// The demo's song has a waveform; the second ask is answered from disk alone.
    #[cfg(feature = "demo")]
    #[test]
    fn a_waveform_is_kept_after_the_first_ask() {
        let world = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../demo/world.json"
        ));
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("klang-waves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let library = Library::demo(world, &dir).unwrap();
        let song = library.search("", 1).unwrap().songs.remove(0);

        let first = library.waveform(&song).unwrap();
        library.forget(&song.id);
        let again = library.waveform(&song).unwrap();
        let files = std::fs::read_dir(dir.join("waves")).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(first.len(), waveform::POINTS);
        assert!(first.iter().all(|p| (0.0..=1.0).contains(p)));
        assert_eq!(first, again, "from the kept file, the audio being gone");
        assert_eq!(files, 1);
    }

    /// The demo's made music has bars; the second ask is answered from disk alone.
    #[cfg(feature = "demo")]
    #[test]
    fn a_grid_is_kept_after_the_first_ask() {
        let world = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../demo/world.json"
        ));
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("klang-grids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let library = Library::demo(world, &dir).unwrap();
        let song = library.search("Friday, Elbe", 1).unwrap().songs.remove(0);

        let first = library.grid(&song).unwrap().expect("a grid");
        library.forget(&song.id);
        let again = library.grid(&song).unwrap();
        let files = std::fs::read_dir(dir.join("grids")).unwrap().count();
        let _ = std::fs::remove_dir_all(&dir);

        let bar = 240. / f64::from(song.bpm.unwrap());
        let bars = f64::from(song.duration_s) / bar;
        assert!(
            (first.downbeats.len() as f64 - bars).abs() <= 2.,
            "{} bars of {bars:.1}",
            first.downbeats.len()
        );
        assert_eq!(
            Some(first),
            again,
            "from the kept file, the audio being gone"
        );
        assert_eq!(files, 1);
    }
}

#[cfg(all(test, feature = "demo"))]
mod stream_tests;

#[cfg(test)]
mod no_server_tests;
