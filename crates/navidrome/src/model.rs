//! What the player sees of the library.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumOrder {
    Newest,
    Recent,
    Frequent,
    Random,
    Starred,
    AlphabeticalByName,
}

impl AlbumOrder {
    /// The `type` parameter of getAlbumList2.
    pub(crate) fn wire(self) -> &'static str {
        match self {
            AlbumOrder::Newest => "newest",
            AlbumOrder::Recent => "recent",
            AlbumOrder::Frequent => "frequent",
            AlbumOrder::Random => "random",
            AlbumOrder::Starred => "starred",
            AlbumOrder::AlphabeticalByName => "alphabeticalByName",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scrobble {
    NowPlaying,
    Played,
}

/// What the person can mark on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Markable {
    Song,
    Album,
    Artist,
}

/// How the person marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Starred,
    Unstarred,
    /// 1 to 5 stars; 0 takes them back.
    Rated(u8),
}

/// OpenSubsonic `replayGain`, gains in dB, peaks linear.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ReplayGain {
    pub track_db: Option<f32>,
    pub album_db: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_peak: Option<f32>,
}

/// Written as it is into the player's kept queue.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_id: String,
    pub duration_s: u32,
    pub suffix: String,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub bpm: Option<u32>,
    pub play_count: u32,
    /// ISO time of the last play.
    pub played: Option<String>,
    pub starred: bool,
    /// The person's own 1 to 5; 0 is none.
    pub rating: u8,
    pub gain: Option<ReplayGain>,
    /// Id for `Client::cover`.
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    /// Id for `Client::artist`; empty if the server gives none.
    pub artist_id: String,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub song_count: u32,
    pub duration_s: u32,
    pub play_count: u32,
    pub played: Option<String>,
    pub starred: bool,
    /// The person's own 1 to 5; 0 is none.
    pub rating: u8,
    /// Id for `Client::cover`.
    pub cover: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub album_count: u32,
    /// Id for `Client::cover`.
    pub cover: Option<String>,
    pub starred: bool,
    /// 0 to 5 stars.
    pub rating: u8,
}

/// What a search found, best first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hits {
    pub songs: Vec<Song>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

/// The words of a song; no lines: the server has none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lyrics {
    /// Timed all or not at all.
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Second of the song it is sung at; none in a text without times.
    pub at_s: Option<f64>,
    /// Empty between verses, or while nobody sings.
    pub text: String,
}
