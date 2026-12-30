//! The demo's past, song by song. The hours per album and year are the world's (`music.history`);
//! here they are only laid over the days.
//!
//! ```text
//!  world: elbnebel, this year, 5.4 h ──▶ its songs one by one, each on a day of the year,
//!                                        at the mean of two throws of the hour
//! ```

use klang_navidrome::Song;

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

/// The days told day by day, today included.
const DIARY_DAYS: i64 = 90;
/// Every so many days nothing was heard.
const QUIET_EVERY: i64 = 5;
/// When the sittings of a day begin (seconds after midnight UTC), and what they are.
const SITTINGS: [(i64, Sitting); 3] = [
    (7 * 3600, Sitting::Songs),
    (12 * 3600, Sitting::Radio),
    (17 * 3600, Sitting::Album),
];
/// Songs of one sitting: two apart from the album, which is told as one from three on.
const FEW: usize = 2;
const MANY: usize = 4;

#[derive(Clone, Copy)]
enum Sitting {
    /// Single songs from here and there.
    Songs,
    Radio,
    /// An album from its first song on.
    Album,
}

/// The last `DIARY_DAYS` up to `today` as someone would have spent them, oldest first: some
/// songs, a stretch of radio, an album. The same day always reads the same.
pub(super) fn diary(songs: &[&Song], today: i64) -> Vec<Listen> {
    let mut log = Vec::new();
    for day in (0..DIARY_DAYS).rev() {
        if day % QUIET_EVERY == QUIET_EVERY - 1 {
            continue;
        }
        let date = today - day;
        let mut dice = Dice(date as u64);
        for (begins, sitting) in SITTINGS {
            let mut at = date * DAY_S + begins + dice.below(HOUR_S as usize) as i64;
            for song in sat(songs, sitting, &mut dice) {
                log.push(Listen {
                    radio: matches!(sitting, Sitting::Radio),
                    ..listen(song, civil_from_days(date).0 as i32, at)
                });
                at += i64::from(song.duration_s);
            }
        }
    }
    log
}

fn sat<'a>(songs: &[&'a Song], sitting: Sitting, dice: &mut Dice) -> Vec<&'a Song> {
    if songs.is_empty() {
        return Vec::new();
    }
    let mut any = || songs[dice.below(songs.len())];
    match sitting {
        Sitting::Songs => (0..FEW).map(|_| any()).collect(),
        Sitting::Radio => (0..MANY).map(|_| any()).collect(),
        Sitting::Album => {
            let album = &any().album_id;
            let of_it = songs.iter().filter(|song| &song.album_id == album);
            of_it.take(MANY).copied().collect()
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
