//! The stations: fixed cuts of the library that play on and on.
//!
//! ```text
//!  stations() ──▶ [mixed, loved, fresh, dusty, decade:1990, …, mood:calm, …]
//!  station_pool(one) ──▶ its songs ──▶ Tuned (chooser) draws from them, reloads when through
//! ```

use std::collections::{BTreeMap, HashSet};

use klang_navidrome::{Album, AlbumOrder, Song};

use crate::catalog::Sound;
use crate::library::{Error, Library};

/// Songs a station needs to appear.
pub const MIN_SONGS: usize = 15;
/// Songs of a pool that is drawn by the server.
const POOL_SONGS: usize = 200;
/// Songs the moods are ranked among; a score is asked for each.
const MOOD_SAMPLE: usize = 200;
/// The lowest and the highest share of a mood's scale.
const MOOD_SHARE: f32 = 0.3;
/// Recently added albums that are "new".
const FRESH_ALBUMS: usize = 20;
/// Rated albums looked through for rated songs.
const RATED_ALBUMS: usize = 30;
/// Stars from which a song is loved.
const LOVED_STARS: u8 = 4;
/// Albums per page when all are read.
const PAGE: usize = 500;
const DECADE: u32 = 10;

const MIXED: &str = "mixed";
const LOVED: &str = "loved";
const FRESH: &str = "fresh";
const DUSTY: &str = "dusty";
const DECADE_PREFIX: &str = "decade:";
const MOOD_PREFIX: &str = "mood:";

/// What AudioMuse-AI hears: energy (calm, awake) and valence (dark, bright).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Calm,
    Awake,
    Dark,
    Bright,
}

const MOODS: [(Mood, &str); 4] = [
    (Mood::Calm, "calm"),
    (Mood::Awake, "awake"),
    (Mood::Dark, "dark"),
    (Mood::Bright, "bright"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Station {
    Mixed,
    Loved,
    Fresh,
    Dusty,
    /// Named by its first year, e.g. 1990.
    Decade(u32),
    Mood(Mood),
}

/// A station there is, and how many songs it has where that is known without asking a score
/// for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub station: Station,
    pub songs: Option<usize>,
}

impl Station {
    /// E.g. `mixed`, `decade:1990`, `mood:calm`.
    pub fn id(self) -> String {
        match self {
            Station::Mixed => MIXED.into(),
            Station::Loved => LOVED.into(),
            Station::Fresh => FRESH.into(),
            Station::Dusty => DUSTY.into(),
            Station::Decade(from) => format!("{DECADE_PREFIX}{from}"),
            Station::Mood(mood) => {
                let named = MOODS.iter().find(|(one, _)| *one == mood);
                format!("{MOOD_PREFIX}{}", named.map_or("", |(_, name)| name))
            }
        }
    }

    pub fn parse(id: &str) -> Option<Station> {
        if let Some(from) = id.strip_prefix(DECADE_PREFIX) {
            let from: u32 = from.parse().ok()?;
            return from.is_multiple_of(DECADE).then_some(Station::Decade(from));
        }
        if let Some(name) = id.strip_prefix(MOOD_PREFIX) {
            let named = MOODS.iter().find(|(_, one)| *one == name);
            return named.map(|(mood, _)| Station::Mood(*mood));
        }
        match id {
            MIXED => Some(Station::Mixed),
            LOVED => Some(Station::Loved),
            FRESH => Some(Station::Fresh),
            DUSTY => Some(Station::Dusty),
            _ => None,
        }
    }
}

impl Library {
    /// The stations with enough songs, in the dial's order. Blocking: reads all albums, the
    /// loved and the long unheard songs.
    pub fn stations(&self, day: i64) -> Result<Vec<Listed>, Error> {
        let albums = self.all_albums()?;
        let total: usize = albums.iter().map(|album| album.song_count as usize).sum();
        let fresh = self.albums(AlbumOrder::Newest, FRESH_ALBUMS, 0)?;
        let fresh = fresh.iter().map(|album| album.song_count as usize).sum();

        let mut counted = vec![
            (Station::Mixed, total),
            (Station::Loved, self.loved()?.len()),
            (Station::Fresh, fresh),
            (Station::Dusty, self.long_unplayed(day, RATED_ALBUMS)?.len()),
        ];
        let mut decades = BTreeMap::new();
        for album in &albums {
            let Some(year) = album.year.filter(|year| *year > 0) else {
                continue;
            };
            *decades.entry(year - year % DECADE).or_insert(0) += album.song_count as usize;
        }
        counted.extend(
            decades
                .into_iter()
                .map(|(from, songs)| (Station::Decade(from), songs)),
        );

        let mut listed: Vec<Listed> = counted
            .into_iter()
            .filter(|(_, songs)| *songs >= MIN_SONGS)
            .map(|(station, songs)| Listed {
                station,
                songs: Some(songs),
            })
            .collect();
        // Their songs are only known by asking a score for each: judged by the sample's size.
        let share = total.min(MOOD_SAMPLE) as f32 * MOOD_SHARE;
        if self.has_audiomuse() && share as usize >= MIN_SONGS {
            listed.extend(MOODS.iter().map(|(mood, _)| Listed {
                station: Station::Mood(*mood),
                songs: None,
            }));
        }
        Ok(listed)
    }

    /// The songs a station draws from, in no order.
    pub fn station_pool(&self, station: Station, day: i64) -> Result<Vec<Song>, Error> {
        match station {
            Station::Mixed => self.random(POOL_SONGS),
            Station::Loved => self.loved(),
            Station::Fresh => {
                let newest = self.shelf(AlbumOrder::Newest, FRESH_ALBUMS)?;
                Ok(newest.into_iter().flat_map(|(_, songs)| songs).collect())
            }
            Station::Dusty => self.long_unplayed(day, RATED_ALBUMS),
            Station::Decade(from) => {
                self.source()?
                    .random_years(POOL_SONGS, from, from + DECADE - 1)
            }
            Station::Mood(mood) => Ok(of_mood(self.catalog(MOOD_SAMPLE)?, mood)),
        }
    }

    /// The songs with a heart, and those with four or five stars on the best rated albums:
    /// the server has no list of rated songs.
    fn loved(&self) -> Result<Vec<Song>, Error> {
        let mut songs = self.source()?.starred()?;
        let mut seen: HashSet<String> = songs.iter().map(|song| song.id.clone()).collect();
        let rated = self.albums(AlbumOrder::Highest, RATED_ALBUMS, 0)?;
        for album in rated.iter().filter(|album| album.rating > 0) {
            let tracks = self.album(&album.id)?.1;
            songs.extend(
                tracks
                    .into_iter()
                    .filter(|song| song.rating >= LOVED_STARS && seen.insert(song.id.clone())),
            );
        }
        Ok(songs)
    }

    fn all_albums(&self) -> Result<Vec<Album>, Error> {
        let mut all = Vec::new();
        loop {
            let page = self.albums(AlbumOrder::AlphabeticalByName, PAGE, all.len())?;
            let last = page.len() < PAGE;
            all.extend(page);
            if last {
                return Ok(all);
            }
        }
    }
}

/// The share of `sounds` that has the mood.
fn of_mood(sounds: Vec<Sound>, mood: Mood) -> Vec<Song> {
    let high = 1.0 - MOOD_SHARE;
    sounds
        .into_iter()
        .filter(|sound| match mood {
            Mood::Calm => sound.energy <= MOOD_SHARE,
            Mood::Awake => sound.energy >= high,
            Mood::Dark => sound.valence <= MOOD_SHARE,
            Mood::Bright => sound.valence >= high,
        })
        .map(|sound| sound.song)
        .collect()
}

#[cfg(test)]
mod tests;
