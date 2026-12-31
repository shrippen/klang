//! The JSON of the Subsonic API and its mapping to the public types.
//! Every field may be missing: servers leave out what they do not know.

use serde::Deserialize;
use serde_json::Value;

mod classic;
mod lyrics;
mod native;
mod release;

use classic::{RawMovement, movements};
pub(crate) use lyrics::{RawLyrics, best_lyrics};
pub(crate) use native::RawNativeSong;
pub(crate) use release::RawAlbumInfo;
use release::{RawName, RawRelease, each, names};

use crate::error::Error;
use crate::html;
use crate::model::{
    Album, Artist, ArtistInfo, Contributor, Genre, InternetRadio, Person, PlayQueue, Playlist,
    ReplayGain, Song,
};

const OK: &str = "ok";
const CODE_AUTH: u32 = 40;
const CODE_TOKEN_UNSUPPORTED: u32 = 41;
const CODE_NOT_FOUND: u32 = 70;
const MS_PER_S: f64 = 1000.0;

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "subsonic-response")]
    response: Value,
}

#[derive(Deserialize)]
struct Failed {
    code: u32,
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
struct Status {
    status: String,
    error: Option<Failed>,
}

/// The `subsonic-response` object of an answer, or the error it reports.
pub(crate) fn response(body: &[u8]) -> Result<Value, Error> {
    let envelope: Envelope = serde_json::from_slice(body).map_err(|_| Error::Malformed)?;
    let status = Status::deserialize(&envelope.response).map_err(|_| Error::Malformed)?;
    if status.status == OK {
        return Ok(envelope.response);
    }

    let failed = status.error.ok_or(Error::Malformed)?;
    Err(match failed.code {
        CODE_AUTH | CODE_TOKEN_UNSUPPORTED => Error::Auth,
        CODE_NOT_FOUND => Error::NotFound,
        code => Error::Server {
            code,
            message: failed.message,
        },
    })
}

/// `value[key]` as `T`; `T::default()` when the key is missing, as with an empty result.
pub(crate) fn field<T: serde::de::DeserializeOwned + Default>(
    value: &Value,
    key: &str,
) -> Result<T, Error> {
    let Some(inner) = value.get(key) else {
        return Ok(T::default());
    };

    serde_json::from_value(inner.clone()).map_err(|_| Error::Malformed)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawGain {
    track_gain: Option<f32>,
    album_gain: Option<f32>,
    track_peak: Option<f32>,
    album_peak: Option<f32>,
}

/// A genre of getGenres; its name is the `value`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawLibraryGenre {
    value: String,
    album_count: u32,
    song_count: u32,
}

impl From<RawLibraryGenre> for Genre {
    fn from(raw: RawLibraryGenre) -> Self {
        Genre {
            name: raw.value,
            album_count: raw.album_count,
            song_count: raw.song_count,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawGenre {
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawContributor {
    role: String,
    sub_role: Option<String>,
    artist: Person,
}

/// One song of a `sonicMatch` list.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct SonicMatch {
    pub(crate) entry: RawSong,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawSong {
    id: String,
    title: String,
    artist: String,
    album: String,
    album_id: String,
    duration: u32,
    suffix: String,
    bit_rate: Option<u32>,
    sampling_rate: Option<u32>,
    bit_depth: Option<u32>,
    channel_count: Option<u32>,
    track: Option<u32>,
    disc_number: Option<u32>,
    year: Option<u32>,
    genre: Option<String>,
    genres: Vec<RawGenre>,
    artists: Vec<Person>,
    album_artists: Vec<Person>,
    contributors: Vec<RawContributor>,
    #[serde(deserialize_with = "each")]
    works: Vec<RawName>,
    #[serde(deserialize_with = "each")]
    movements: Vec<RawMovement>,
    bpm: Option<u32>,
    play_count: u32,
    played: Option<String>,
    /// The time it was starred.
    starred: Option<String>,
    user_rating: u8,
    replay_gain: Option<RawGain>,
    cover_art: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawAlbum {
    id: String,
    name: String,
    artist: String,
    artist_id: String,
    year: Option<u32>,
    genre: Option<String>,
    song_count: u32,
    duration: u32,
    play_count: u32,
    played: Option<String>,
    starred: Option<String>,
    user_rating: u8,
    cover_art: Option<String>,
    #[serde(flatten)]
    release: RawRelease,
    song: Vec<RawSong>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawArtist {
    id: String,
    name: String,
    album_count: u32,
    cover_art: Option<String>,
    starred: Option<String>,
    user_rating: u8,
    album: Vec<RawAlbum>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawArtistInfo {
    biography: String,
    similar_artist: Vec<RawArtist>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawPlaylist {
    id: String,
    name: String,
    comment: String,
    owner: String,
    song_count: u32,
    duration: u32,
    cover_art: Option<String>,
    readonly: bool,
    entry: Vec<RawSong>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawInternetRadios {
    #[serde(deserialize_with = "each")]
    pub(crate) internet_radio_station: Vec<RawInternetRadio>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawInternetRadio {
    id: String,
    name: String,
    stream_url: String,
    home_page_url: Option<String>,
    cover_art: Option<String>,
}

impl RawInternetRadio {
    /// None without an id or an address: nothing to name or to receive.
    pub(crate) fn into_radio(self) -> Option<InternetRadio> {
        if self.id.is_empty() || self.stream_url.is_empty() {
            return None;
        }
        Some(InternetRadio {
            id: self.id,
            name: self.name,
            stream_url: self.stream_url,
            home_page: self.home_page_url.filter(|page| !page.is_empty()),
            cover: cover(self.cover_art),
        })
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RawPlayQueue {
    entry: Vec<RawSong>,
    current: Option<String>,
    /// Milliseconds.
    position: u64,
    changed: String,
    changed_by: String,
}

impl From<RawPlayQueue> for PlayQueue {
    fn from(raw: RawPlayQueue) -> Self {
        PlayQueue {
            songs: raw.entry.into_iter().map(Song::from).collect(),
            current: raw.current,
            position_s: raw.position as f64 / MS_PER_S,
            changed: raw.changed,
            changed_by: raw.changed_by,
        }
    }
}

/// Servers write an empty id for no picture.
fn cover(id: Option<String>) -> Option<String> {
    id.filter(|id| !id.is_empty())
}

impl From<RawGain> for ReplayGain {
    fn from(raw: RawGain) -> Self {
        ReplayGain {
            track_db: raw.track_gain,
            album_db: raw.album_gain,
            track_peak: raw.track_peak,
            album_peak: raw.album_peak,
        }
    }
}

impl From<RawSong> for Song {
    fn from(raw: RawSong) -> Self {
        let gain = ReplayGain::from(raw.replay_gain.unwrap_or_default());

        Song {
            id: raw.id,
            title: raw.title,
            artist: raw.artist,
            album: raw.album,
            album_id: raw.album_id,
            duration_s: raw.duration,
            suffix: raw.suffix,
            // Servers write 0 for what they do not know.
            bit_rate: raw.bit_rate.filter(|n| *n > 0),
            sampling_rate: raw.sampling_rate.filter(|n| *n > 0),
            bit_depth: raw.bit_depth.filter(|n| *n > 0),
            channels: raw.channel_count.filter(|n| *n > 0),
            track: raw.track,
            disc: raw.disc_number,
            year: raw.year,
            genre: raw.genre,
            genres: raw.genres.into_iter().map(|genre| genre.name).collect(),
            artists: raw.artists,
            album_artists: raw.album_artists,
            contributors: raw
                .contributors
                .into_iter()
                .map(|c| Contributor {
                    role: c.role,
                    sub_role: c.sub_role.filter(|role| !role.is_empty()),
                    person: c.artist,
                })
                .collect(),
            works: names(raw.works),
            movements: movements(raw.movements),
            // Servers write 0 for an unknown tempo.
            bpm: raw.bpm.filter(|bpm| *bpm > 0),
            play_count: raw.play_count,
            played: raw.played,
            starred: raw.starred.is_some(),
            rating: raw.user_rating,
            gain: (gain != ReplayGain::default()).then_some(gain),
            cover: cover(raw.cover_art),
        }
    }
}

impl From<RawAlbum> for Album {
    fn from(raw: RawAlbum) -> Self {
        Album {
            id: raw.id,
            name: raw.name,
            artist: raw.artist,
            artist_id: raw.artist_id,
            year: raw.year,
            genre: raw.genre,
            song_count: raw.song_count,
            duration_s: raw.duration,
            play_count: raw.play_count,
            played: raw.played,
            starred: raw.starred.is_some(),
            rating: raw.user_rating,
            cover: cover(raw.cover_art),
            release: raw.release.into(),
        }
    }
}

impl From<RawArtist> for Artist {
    fn from(raw: RawArtist) -> Self {
        Artist {
            id: raw.id,
            name: raw.name,
            album_count: raw.album_count,
            cover: cover(raw.cover_art),
            starred: raw.starred.is_some(),
            rating: raw.user_rating,
        }
    }
}

impl From<RawArtistInfo> for ArtistInfo {
    fn from(raw: RawArtistInfo) -> Self {
        ArtistInfo {
            biography: html::plain(&raw.biography),
            similar: raw.similar_artist.into_iter().map(Artist::from).collect(),
        }
    }
}

impl RawArtist {
    pub fn into_parts(mut self) -> (Artist, Vec<Album>) {
        let albums = std::mem::take(&mut self.album);

        (
            Artist::from(self),
            albums.into_iter().map(Album::from).collect(),
        )
    }
}

impl From<RawPlaylist> for Playlist {
    fn from(raw: RawPlaylist) -> Self {
        Playlist {
            id: raw.id,
            name: raw.name,
            comment: raw.comment,
            owner: raw.owner,
            song_count: raw.song_count,
            duration_s: raw.duration,
            cover: cover(raw.cover_art),
            readonly: raw.readonly,
        }
    }
}

impl RawPlaylist {
    pub fn into_parts(mut self) -> (Playlist, Vec<Song>) {
        let songs = std::mem::take(&mut self.entry);

        (
            Playlist::from(self),
            songs.into_iter().map(Song::from).collect(),
        )
    }
}

impl RawAlbum {
    pub fn into_parts(self) -> (Album, Vec<Song>) {
        let songs = self.song.into_iter().map(Song::from).collect();
        let songs_taken = RawAlbum {
            song: Vec::new(),
            ..self
        };

        (Album::from(songs_taken), songs)
    }
}
