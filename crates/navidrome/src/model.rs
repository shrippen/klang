//! What the player sees of the library.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlbumOrder {
    Newest,
    Recent,
    Frequent,
    Random,
    Starred,
    AlphabeticalByName,
    AlphabeticalByArtist,
    /// Best rated first.
    Highest,
    /// Albums released from the first year to the second, both included; newest first
    /// if the first year is the later one.
    Years(u32, u32),
    /// The albums of one genre, by its name.
    Genre(String),
}

impl AlbumOrder {
    /// The `type` parameter of getAlbumList2.
    pub(crate) fn wire(&self) -> &'static str {
        match self {
            AlbumOrder::Newest => "newest",
            AlbumOrder::Recent => "recent",
            AlbumOrder::Frequent => "frequent",
            AlbumOrder::Random => "random",
            AlbumOrder::Starred => "starred",
            AlbumOrder::AlphabeticalByName => "alphabeticalByName",
            AlbumOrder::AlphabeticalByArtist => "alphabeticalByArtist",
            AlbumOrder::Highest => "highest",
            AlbumOrder::Years(..) => "byYear",
            AlbumOrder::Genre(_) => "byGenre",
        }
    }

    /// The extra parameters of getAlbumList2 this order needs.
    pub(crate) fn extra(&self) -> Vec<(&'static str, String)> {
        match self {
            AlbumOrder::Years(from, to) => {
                vec![("fromYear", from.to_string()), ("toYear", to.to_string())]
            }
            AlbumOrder::Genre(name) => vec![("genre", name.clone())],
            _ => Vec::new(),
        }
    }
}

/// A genre of the library with what it holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Genre {
    pub name: String,
    pub album_count: u32,
    pub song_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scrobble {
    NowPlaying,
    Played,
}

/// How a song stands, as told to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Playing,
    Paused,
    Stopped,
}

/// Where a song is, for the server's "now playing" list.
#[derive(Debug, Clone, PartialEq)]
pub struct Playback {
    pub id: String,
    pub state: PlayState,
    pub position_s: f64,
    /// Speed: 1.0 is normal.
    pub rate: f64,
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

/// A person or group the server knows by id.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Person {
    pub id: String,
    pub name: String,
}

/// Who did what on a song: the role (`producer`) and, for some, the sub role (the instrument).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Contributor {
    pub role: String,
    pub sub_role: Option<String>,
    pub person: Person,
}

/// A movement of a work, e.g. 2 of 4, "Andante con moto".
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Movement {
    /// Empty if only the number is told.
    pub name: String,
    pub number: Option<u32>,
    pub count: Option<u32>,
}

/// The file format of a transcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    Opus,
    Mp3,
}

impl Codec {
    /// The Subsonic `format` parameter, which is also the file ending.
    pub fn name(self) -> &'static str {
        match self {
            Codec::Opus => "opus",
            Codec::Mp3 => "mp3",
        }
    }
}

/// How a song file comes from the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Delivery {
    /// The file as stored.
    #[default]
    Original,
    /// Converted by the server to `codec`, at most `max_kbps` kbit/s.
    Transcoded { codec: Codec, max_kbps: u32 },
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
    /// kbit/s, Hz, bits and channels of the file; OpenSubsonic, so plain Subsonic leaves them out.
    pub bit_rate: Option<u32>,
    pub sampling_rate: Option<u32>,
    pub bit_depth: Option<u32>,
    pub channels: Option<u32>,
    pub track: Option<u32>,
    pub disc: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    /// All genres; empty if the server sends only `genre`.
    pub genres: Vec<String>,
    pub artists: Vec<Person>,
    pub album_artists: Vec<Person>,
    pub contributors: Vec<Contributor>,
    /// Classical: the names of the works and the movements; OpenSubsonic.
    pub works: Vec<String>,
    pub movements: Vec<Movement>,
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

/// What an album says about itself as a release; OpenSubsonic, all of it optional.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Release {
    /// The edition, e.g. "Deluxe Edition"; empty if not told.
    pub version: String,
    /// E.g. "Album", "EP", "Compilation", as tagged.
    pub types: Vec<String>,
    pub labels: Vec<String>,
    /// The year it first came out, and that of this release.
    pub original_year: Option<u32>,
    pub year: Option<u32>,
    pub disc_titles: Vec<DiscTitle>,
    pub genres: Vec<String>,
    pub moods: Vec<String>,
    pub compilation: bool,
}

/// The name of one disc of an album.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DiscTitle {
    pub disc: u32,
    pub title: String,
}

/// Written as it is into the player's kept names, as `Artist` is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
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
    pub release: Release,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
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

/// What the server knows about an artist beyond their albums.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ArtistInfo {
    /// Plain text; empty if the server has none.
    pub biography: String,
    /// Artists that sound alike, as the server's sources (Last.fm) see it.
    pub similar: Vec<Artist>,
}

/// A list of songs the server keeps; a smart one fills itself by rules.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub comment: String,
    pub owner: String,
    pub song_count: u32,
    pub duration_s: u32,
    /// Id for `Client::cover`.
    pub cover: Option<String>,
    /// The person may not change it (a smart playlist, or somebody else's).
    pub readonly: bool,
}

/// An internet radio station the server keeps: an address that is not the server's.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct InternetRadio {
    pub id: String,
    pub name: String,
    /// What is received: the audio itself or a list (`.m3u`, `.pls`).
    pub stream_url: String,
    pub home_page: Option<String>,
    /// Id for `Client::cover`.
    pub cover: Option<String>,
}

/// Without the address, which can carry a password.
impl std::fmt::Debug for InternetRadio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InternetRadio")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The play queue the server keeps for the person, saved by whichever program was last.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayQueue {
    pub songs: Vec<Song>,
    /// Id of the song it stands at.
    pub current: Option<String>,
    /// The second of that song.
    pub position_s: f64,
    /// When it was saved, by the server's clock (ISO time).
    pub changed: String,
    /// The name of the program that saved it.
    pub changed_by: String,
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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line {
    /// Second of the song it is sung at; none in a text without times.
    pub at_s: Option<f64>,
    /// Empty between verses, or while nobody sings.
    pub text: String,
    /// `text` cut where each word (or syllable) begins: the pieces joined are `text`.
    /// Empty where only the line is timed.
    pub words: Vec<Word>,
    /// Other writings of this line.
    pub also: Also,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Word {
    /// With the untimed text after it, e.g. "night " of "night drive".
    pub text: String,
    /// Second of the song it is sung at.
    pub at_s: f64,
    pub end_s: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Also {
    pub translations: Vec<Translation>,
    /// The line in another script, e.g. romaji.
    pub pronunciation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Translation {
    /// ISO 639 code as the server says it; "und" or "xxx": not known.
    pub lang: String,
    pub text: String,
}
