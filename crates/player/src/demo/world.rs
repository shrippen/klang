//! Reads the demo world (`demo/world.json`, key `music`) into songs and albums.
//!
//! ```text
//!  world.json ─▶ Music { albums, history } ─▶ Vec<Album> + Vec<Track> + Vec<YearShare>
//!               "@date-21" (days relative to today) ─▶ ISO time of the last play
//! ```

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use klang_navidrome::{Album, Song};
use serde::Deserialize;

use crate::history::YearShare;

const DAY_S: u64 = 86_400;
/// A world day is a date; the play happened at midday UTC so any time zone shows that day.
const PLAYED_AT: &str = "12:00:00Z";
const RELATIVE_DAY: &str = "@date";
const SUFFIX: &str = "wav";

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
}

/// Today as days since 1970-01-01; `DEMO_TODAY=YYYY-MM-DD` fixes it.
pub(super) fn today() -> i64 {
    if let Some(day) = std::env::var("DEMO_TODAY")
        .ok()
        .and_then(|iso| parse_day(&iso))
    {
        return day;
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    (seconds / DAY_S) as i64
}

pub(super) fn load(path: &Path, today: i64) -> Result<Loaded, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))?;
    let file: File =
        serde_json::from_str(&text).map_err(|why| format!("{}: {why}", path.display()))?;

    let mut albums = Vec::new();
    let mut tracks = Vec::new();
    for data in file.music.albums {
        let played = played(&data.last_played, today)?;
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
    })
}

fn album(data: &AlbumData, played: &str) -> Album {
    Album {
        id: data.id.clone(),
        name: data.title.clone(),
        artist: data.artist.clone(),
        year: Some(data.year),
        genre: Some(data.genre.clone()),
        song_count: data.tracks.len() as u32,
        duration_s: data.tracks.iter().map(|track| track.length_s).sum(),
        play_count: data.plays,
        played: Some(played.to_string()),
        starred: data.starred,
    }
}

fn album_tracks(data: AlbumData, played: &str) -> Vec<Track> {
    let mut out = Vec::new();
    for (index, track) in data.tracks.into_iter().enumerate() {
        let number = index as u32 + 1;
        let song = Song {
            id: format!("{}-{number:02}", data.id),
            title: track.title,
            artist: data.artist.clone(),
            album: data.title.clone(),
            album_id: data.id.clone(),
            duration_s: track.length_s,
            suffix: SUFFIX.into(),
            track: Some(number),
            year: Some(data.year),
            genre: Some(data.genre.clone()),
            bpm: Some(track.bpm),
            play_count: data.plays,
            played: Some(played.to_string()),
            starred: data.starred,
            gain: None,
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

fn parse_day(iso: &str) -> Option<i64> {
    let mut parts = iso
        .get(..10)?
        .split('-')
        .map(|part| part.parse::<i64>().ok());
    Some(days_from_civil(
        parts.next()??,
        parts.next()??,
        parts.next()??,
    ))
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-29 as days since 1970-01-01.
    const DAY: i64 = 20_786;

    #[test]
    fn days_and_dates_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 11, 29), DAY);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(DAY), (2026, 11, 29));
        // leap day
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(
            days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28),
            2
        );
    }

    #[test]
    fn a_day_is_read_from_the_front_of_an_iso_text() {
        assert_eq!(parse_day("2026-11-29"), Some(DAY));
        assert_eq!(parse_day("2026-11-29T12:00:00Z"), Some(DAY));
        assert_eq!(parse_day("2026-11"), None);
        assert_eq!(parse_day("not a date"), None);
    }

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
