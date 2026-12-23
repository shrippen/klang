//! Reads the demo world (`demo/world.json`, key `music`) into songs and albums.
//!
//! ```text
//!  world.json ─▶ Music { albums, history } ─▶ Vec<Album> + Vec<Track> + Vec<YearShare>
//!               "@date-21" (days relative to today) ─▶ ISO time of the last play
//! ```

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use klang_navidrome::{Album, DiscTitle, Person, Release, Song};
use serde::Deserialize;

use crate::date::{civil_from_days, parse_day};
use crate::history::YearShare;

/// A world day is a date; the play happened at midday UTC so any time zone shows that day.
const PLAYED_AT: &str = "12:00:00Z";
const RELATIVE_DAY: &str = "@date";
const SUFFIX: &str = "wav";
// What a 16 bit, 44.1 kHz stereo wav file says about itself.
const DEMO_RATE_HZ: u32 = 44_100;
const DEMO_DEPTH_BITS: u32 = 16;
const DEMO_CHANNELS: u32 = 2;
const DEMO_KBIT_S: u32 = 1411;

#[derive(Deserialize)]
struct File {
    music: Music,
}

#[derive(Deserialize)]
struct Music {
    albums: Vec<AlbumData>,
    history: Vec<HistoryData>,
}

#[derive(Deserialize)]
struct AlbumData {
    id: String,
    title: String,
    artist: String,
    year: u32,
    genre: String,
    plays: u32,
    last_played: String,
    starred: bool,
    tracks: Vec<TrackData>,
    #[serde(flatten)]
    liner: LinerData,
}

/// What an album may say beyond that; the world leaves out what it does not make up.
#[derive(Deserialize, Default)]
#[serde(default)]
struct LinerData {
    version: String,
    types: Vec<String>,
    labels: Vec<String>,
    original_year: Option<u32>,
    release_year: Option<u32>,
    /// One name per disc, from disc 1 on.
    disc_titles: Vec<String>,
    genres: Vec<String>,
    moods: Vec<String>,
    compilation: bool,
    notes: String,
}

#[derive(Deserialize)]
struct TrackData {
    title: String,
    length_s: u32,
    bpm: u32,
    key: String,
    scale: String,
    energy: f32,
    valence: f32,
    words: Vec<String>,
    moods: BTreeMap<String, f32>,
    #[serde(default)]
    disc: Option<u32>,
}

#[derive(Deserialize)]
struct HistoryData {
    album: String,
    year: i32,
    hours: f64,
}

/// One song with everything the world says about how it sounds.
pub(super) struct Track {
    pub(super) song: Song,
    pub(super) genre: String,
    pub(super) key: String,
    pub(super) scale: String,
    pub(super) energy: f32,
    pub(super) valence: f32,
    pub(super) words: Vec<String>,
    /// Strongest first, as AudioMuse-AI sends them.
    pub(super) moods: Vec<(String, f32)>,
}

pub(super) struct Loaded {
    pub(super) albums: Vec<Album>,
    pub(super) tracks: Vec<Track>,
    pub(super) history: Vec<YearShare>,
    /// Album id to its notes.
    pub(super) notes: HashMap<String, String>,
}

pub(super) fn load(path: &Path, today: i64) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))?;
    let file: File =
        serde_json::from_str(&text).map_err(|why| format!("{}: {why}", path.display()))?;

    let mut albums = Vec::new();
    let mut tracks = Vec::new();
    let mut notes = HashMap::new();
    for data in file.music.albums {
        let played = played(&data.last_played, today)?;
        notes.insert(data.id.clone(), data.liner.notes.clone());
        albums.push(album(&data, &played));
        tracks.extend(album_tracks(data, &played));
    }

    let history = file
        .music
        .history
        .into_iter()
        .map(|row| YearShare {
            year: row.year,
            album_id: row.album,
            hours: row.hours,
        })
        .collect();
    Ok(Loaded {
        albums,
        tracks,
        history,
        notes,
    })
}

fn album(data: &AlbumData, played: &str) -> Album {
    Album {
        id: data.id.clone(),
        name: data.title.clone(),
        artist: data.artist.clone(),
        artist_id: data.artist.clone(),
        year: Some(data.year),
        genre: Some(data.genre.clone()),
        song_count: data.tracks.len() as u32,
        duration_s: data.tracks.iter().map(|track| track.length_s).sum(),
        play_count: data.plays,
        played: Some(played.to_string()),
        starred: data.starred,
        rating: 0,
        cover: Some(data.id.clone()),
        release: release(&data.liner),
    }
}

fn release(liner: &LinerData) -> Release {
    let discs = liner.disc_titles.iter().zip(1..);

    Release {
        version: liner.version.clone(),
        types: liner.types.clone(),
        labels: liner.labels.clone(),
        original_year: liner.original_year,
        year: liner.release_year,
        disc_titles: discs
            .map(|(title, disc)| DiscTitle {
                disc,
                title: title.clone(),
            })
            .collect(),
        genres: liner.genres.clone(),
        moods: liner.moods.clone(),
        compilation: liner.compilation,
    }
}

fn album_tracks(data: AlbumData, played: &str) -> Vec<Track> {
    let mut out = Vec::new();
    for (index, track) in data.tracks.into_iter().enumerate() {
        let number = index as u32 + 1;
        let person = Person {
            id: data.artist.clone(),
            name: data.artist.clone(),
        };
        let song = Song {
            id: format!("{}-{number:02}", data.id),
            title: track.title,
            artist: data.artist.clone(),
            album: data.title.clone(),
            album_id: data.id.clone(),
            duration_s: track.length_s,
            suffix: SUFFIX.into(),
            bit_rate: Some(DEMO_KBIT_S),
            sampling_rate: Some(DEMO_RATE_HZ),
            bit_depth: Some(DEMO_DEPTH_BITS),
            channels: Some(DEMO_CHANNELS),
            track: Some(number),
            disc: track.disc,
            year: Some(data.year),
            genre: Some(data.genre.clone()),
            genres: vec![data.genre.clone()],
            artists: vec![person.clone()],
            album_artists: vec![person],
            contributors: Vec::new(),
            works: Vec::new(),
            movements: Vec::new(),
            bpm: Some(track.bpm),
            play_count: data.plays,
            played: Some(played.to_string()),
            starred: data.starred,
            rating: 0,
            gain: None,
            cover: Some(data.id.clone()),
        };

        let mut moods: Vec<(String, f32)> = track.moods.into_iter().collect();
        moods.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.push(Track {
            song,
            genre: data.genre.clone(),
            key: track.key,
            scale: track.scale,
            energy: track.energy,
            valence: track.valence,
            words: track.words,
            moods,
        });
    }
    out
}

/// The ISO time of a world day: `@date-21` is 21 days before today, else an ISO date.
fn played(text: &str, today: i64) -> Result<String, String> {
    let day = match text.strip_prefix(RELATIVE_DAY) {
        Some(offset) => {
            today
                + offset
                    .parse::<i64>()
                    .map_err(|why| format!("{text}: {why}"))?
        }
        None => parse_day(text).ok_or_else(|| format!("not a day: {text}"))?,
    };
    let (year, month, date) = civil_from_days(day);
    Ok(format!("{year:04}-{month:02}-{date:02}T{PLAYED_AT}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-29 as days since 1970-01-01.
    const DAY: i64 = 20_786;

    #[test]
    fn played_takes_relative_and_absolute_days() {
        let at = |date: &str| format!("{date}T{PLAYED_AT}");
        assert_eq!(played("@date-21", DAY).unwrap(), at("2026-11-08"));
        assert_eq!(played("@date-0", DAY).unwrap(), at("2026-11-29"));
        assert_eq!(played("2020-02-29", DAY).unwrap(), at("2020-02-29"));
        assert!(played("@date-x", DAY).is_err());
        assert!(played("later", DAY).is_err());
    }
}
