//! The demo's past, song by song. The hours per album and year are the world's (`music.history`);
//! here they are only laid over the days.
//!
//! ```text
//!  world: elbnebel, this year, 5.4 h ──▶ its songs one by one, each on a day of the year,
//!                                        at the mean of two throws of the hour
//! ```
//!
//! The history day by day is klang's own to make up: its numbers are in `diary.yaml`.

use klang_navidrome::Song;
use serde::Deserialize;

use crate::date::{civil_from_days, days_from_civil};
use crate::history::{Listen, YearShare};

const DAY_S: i64 = 86_400;
const HOUR_S: f64 = 3600.0;
const YEAR_DAYS: f64 = 365.0;

/// The listens of this year and the last, up to `today` (days since 1970-01-01), oldest
/// first. The world's last year counts as this one, with the share of it that has passed.
pub(super) fn made(history: &[YearShare], songs: &[&Song], today: i64) -> Vec<Listen> {
    let this_year = civil_from_days(today).0;
    let newest = history.iter().map(|share| share.year).max().unwrap_or(0);
    let mut dice = Dice(0);
    let mut log = Vec::new();
    for share in history.iter().filter(|share| share.year >= newest - 1) {
        let year = this_year - i64::from(newest - share.year);
        let begins = days_from_civil(year, 1, 1);
        let days = today.min(days_from_civil(year + 1, 1, 1)) - begins;
        let album: Vec<&Song> = songs
            .iter()
            .copied()
            .filter(|song| song.album_id == share.album_id && song.duration_s > 0)
            .collect();
        if days <= 0 || album.is_empty() {
            continue;
        }

        let passed = (days as f64 / YEAR_DAYS).min(1.0);
        let mut left = share.hours * passed * HOUR_S;
        while left > 0.0 {
            // The smaller of two throws: an album's first songs are heard more often.
            let song = album[dice.below(album.len()).min(dice.below(album.len()))];
            let second = (dice.below(DAY_S as usize) + dice.below(DAY_S as usize)) / 2;
            let day = begins + dice.below(days as usize) as i64;
            log.push(listen(song, year as i32, day * DAY_S + second as i64));
            left -= f64::from(song.duration_s);
        }
    }
    log.sort_by_key(|listen| listen.at);
    log
}

fn listen(song: &Song, year: i32, at: i64) -> Listen {
    let seconds = f64::from(song.duration_s);
    Listen::of(song, seconds, year, at + i64::from(song.duration_s))
}

const DIARY: &str = include_str!("diary.yaml");

/// How the demo's days are spent (`diary.yaml`).
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Habits {
    /// The days told day by day, today included.
    days: i64,
    quiet_every: i64,
    late_s: usize,
    sittings: Vec<Sitting>,
}

#[derive(Deserialize)]
struct Sitting {
    hour: i64,
    what: What,
    songs: usize,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum What {
    /// Single songs from here and there.
    Songs,
    Radio,
    /// An album from its first song on.
    Album,
}

/// The days up to `now` (Unix seconds) as someone would have spent them, oldest first: some
/// songs, a stretch of radio, an album. The same day always reads the same; of today only
/// what has ended.
pub(super) fn diary(songs: &[&Song], now: i64) -> Vec<Listen> {
    // Shipped with the program and read by a test: it cannot fail.
    let habits: Habits = serde_norway::from_str(DIARY).expect("the demo's diary");
    let today = now / DAY_S;
    let mut log = Vec::new();
    for day in (0..habits.days).rev() {
        if day % habits.quiet_every == habits.quiet_every - 1 {
            continue;
        }
        let date = today - day;
        let mut dice = Dice(date as u64);
        for sitting in &habits.sittings {
            let late = dice.below(habits.late_s) as i64;
            let mut at = date * DAY_S + sitting.hour * HOUR_S as i64 + late;
            for song in sat(songs, sitting, &mut dice) {
                let heard = Listen {
                    radio: matches!(sitting.what, What::Radio),
                    ..listen(song, civil_from_days(date).0 as i32, at)
                };
                at += i64::from(song.duration_s);
                if at <= now {
                    log.push(heard);
                }
            }
        }
    }
    log
}

fn sat<'a>(songs: &[&'a Song], sitting: &Sitting, dice: &mut Dice) -> Vec<&'a Song> {
    if songs.is_empty() {
        return Vec::new();
    }
    let mut any = || songs[dice.below(songs.len())];
    match sitting.what {
        What::Songs | What::Radio => (0..sitting.songs).map(|_| any()).collect(),
        What::Album => {
            let album = &any().album_id;
            let of_it = songs.iter().filter(|song| &song.album_id == album);
            of_it.take(sitting.songs).copied().collect()
        }
    }
}

/// Splitmix64: the same throws in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}
