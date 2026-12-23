//! A made past of the demo's songs, worked out from the day alone: numbers, no data.

use klang_navidrome::Song;

use crate::history::Listen;

const DAY_S: i64 = 86_400;
const DAYS: i64 = 365;
/// Of this many days one has no music.
const SILENT_ONE_IN: u64 = 5;
const SONGS_A_DAY_MOST: u64 = 14;
/// The hours (UTC) a day of music may begin at: more often in the evening.
const BEGINS: [i64; 12] = [6, 7, 11, 16, 17, 18, 19, 19, 20, 20, 21, 21];

/// The listens of the year before `today` (days since 1970-01-01), oldest first.
pub(super) fn made(songs: &[&Song], today: i64) -> Vec<Listen> {
    let count = songs.len() as u64;
    if count == 0 {
        return Vec::new();
    }
    let mut log = Vec::new();
    for day in today - DAYS..today {
        let mut dice = Dice(day as u64);
        if dice.below(SILENT_ONE_IN) == 0 {
            continue;
        }
        let mut at = day * DAY_S + BEGINS[dice.below(BEGINS.len() as u64) as usize] * 3600;
        // Where in the songs this month's favourites lie.
        let favourite = (day / 30) as u64 * 7;
        for _ in 0..=dice.below(SONGS_A_DAY_MOST) {
            // The product of two throws leans to the front: a few songs are heard often.
            let near = dice.below(count) * dice.below(count) / count;
            let song = songs[((favourite + near) % count) as usize];
            let ends = at + i64::from(song.duration_s);
            if ends >= (day + 1) * DAY_S {
                break;
            }
            log.push(listen(song, at));
            at = ends;
        }
    }
    log
}

fn listen(song: &Song, at: i64) -> Listen {
    let seconds = f64::from(song.duration_s);
    let year = crate::date::civil_from_days(at.div_euclid(DAY_S)).0 as i32;
    Listen::of(song, seconds, year, at + i64::from(song.duration_s))
}

/// Splitmix64: the same throws for the same day.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}
