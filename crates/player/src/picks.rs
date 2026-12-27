//! Three albums to put on today, each with the reason it was picked.

use klang_navidrome::{Album, AlbumOrder, Song};

use crate::date::parse_day;
use crate::library::{Error, Library};

/// Albums looked at per list: enough for another choice every day.
const LOOKED_AT: usize = 60;
/// The share of the often played ones whose last play is longest ago.
const LONG_AGO_SHARE: usize = 4;
/// Days without a play until it is called long.
const LONG_AGO_DAYS: i64 = 90;
/// Days without a play until an often played album counts as "not heard for long".
const UNHEARD_DAYS: i64 = 180;
/// Albums per page asked of the server for `unheard`.
const PAGE: usize = 100;
/// Pages of most played albums looked through for `unheard`.
const PAGES: usize = 2;

/// Why an album was picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Played often.
    Often,
    /// Played often once, and not for months.
    LongAgo,
    /// Hardly ever played.
    Barely,
}

impl Library {
    /// The albums for this `day` (see `today`): the first two stay the same all day, as long
    /// as nothing else is played.
    pub fn picks(&self, day: i64) -> Result<Vec<(Reason, Album)>, Error> {
        let often = self.albums(AlbumOrder::Frequent, LOOKED_AT, 0)?;
        let any = self.albums(AlbumOrder::Random, LOOKED_AT, 0)?;
        Ok(pick(often, any, day))
    }

    /// Up to `count` of the most played albums (the first 200) that were last played at
    /// least `UNHEARD_DAYS` before `day`, most played first.
    pub fn unheard(&self, day: i64, count: usize) -> Result<Vec<Album>, Error> {
        let mut often = Vec::new();
        for page in 0..PAGES {
            let got = self.albums(AlbumOrder::Frequent, PAGE, page * PAGE)?;
            let last = got.len() < PAGE;
            often.extend(got);
            if last {
                break;
            }
        }
        Ok(unheard_of(often, day, count))
    }

    /// The songs of the `unheard` albums (up to `albums`) that were played, and not since
    /// `UNHEARD_DAYS` before `day`.
    pub(crate) fn long_unplayed(&self, day: i64, albums: usize) -> Result<Vec<Song>, Error> {
        let mut songs = Vec::new();
        for album in self.unheard(day, albums)? {
            songs.extend(self.album(&album.id)?.1);
        }
        songs.retain(|song| {
            let last = song.played.as_deref().and_then(parse_day);
            // A server that tells no time per song: its album rested.
            song.play_count > 0 && last.is_none_or(|last| day - last >= UNHEARD_DAYS)
        });
        Ok(songs)
    }
}

/// The played albums of `often` whose last play is long ago, most played first.
fn unheard_of(mut often: Vec<Album>, day: i64, count: usize) -> Vec<Album> {
    often.retain(|album| album.play_count > 0 && rested(album, day, UNHEARD_DAYS));
    // Stable: albums with equally many plays stay in the server's order.
    often.sort_by_key(|album| std::cmp::Reverse(album.play_count));
    often.truncate(count);
    often
}

/// `often`: most played first. `any`: a sample of the whole library.
fn pick(mut often: Vec<Album>, any: Vec<Album>, day: i64) -> Vec<(Reason, Album)> {
    let mut picks = Vec::new();
    often.retain(|album| album.play_count > 0);

    // ISO times sort by age. At least one, unless it is the only album played at all.
    let mut by_age: Vec<&Album> = often
        .iter()
        .filter(|album| album.played.is_some())
        .collect();
    by_age.sort_by(|a, b| a.played.cmp(&b.played));
    let old = match often.len() {
        0 | 1 => 0,
        count => (count / LONG_AGO_SHARE).max(1),
    };
    by_age.truncate(old);
    by_age.retain(|album| rested(album, day, LONG_AGO_DAYS));
    let long_ago = of_day(&by_age, day).map(|album| (*album).clone());

    let others: Vec<&Album> = often
        .iter()
        .filter(|album| long_ago.as_ref().is_none_or(|old| old.id != album.id))
        .collect();
    let most_played = &others[..others.len().div_ceil(2)];
    if let Some(album) = of_day(most_played, day) {
        picks.push((Reason::Often, (*album).clone()));
    }
    picks.extend(long_ago.map(|album| (Reason::LongAgo, album)));

    let barely = any
        .into_iter()
        .filter(|album| picks.iter().all(|(_, picked)| picked.id != album.id))
        .min_by_key(|album| album.play_count);
    picks.extend(barely.map(|album| (Reason::Barely, album)));
    picks
}

/// Its last play is at least `days` ago.
fn rested(album: &Album, day: i64, days: i64) -> bool {
    let last = album.played.as_deref().and_then(parse_day);
    last.is_some_and(|last| day - last >= days)
}

fn of_day<T>(list: &[T], day: i64) -> Option<&T> {
    let at = day.checked_rem_euclid(list.len() as i64)?;
    list.get(at as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-17.
    const DAY: i64 = 20_804;

    fn album(id: &str, plays: u32, played: Option<&str>) -> Album {
        Album {
            id: id.into(),
            play_count: plays,
            played: played.map(String::from),
            ..Album::default()
        }
    }

    fn ids(picks: &[(Reason, Album)]) -> Vec<(Reason, &str)> {
        picks
            .iter()
            .map(|(reason, album)| (*reason, album.id.as_str()))
            .collect()
    }

    #[test]
    fn one_album_per_reason() {
        let often = vec![
            album("a", 90, Some("2026-12-10")),
            album("b", 50, Some("2026-12-01")),
            album("c", 40, Some("2024-02-01")),
            album("d", 2, Some("2026-11-01")),
        ];
        let any = vec![
            album("a", 90, None),
            album("x", 3, None),
            album("y", 0, None),
        ];
        // Of b, a (the more played half of a, b, d) one per day.
        let today = pick(often.clone(), any.clone(), DAY);
        let next = pick(often, any, DAY + 1);
        let rest = [(Reason::LongAgo, "c"), (Reason::Barely, "y")];
        assert_eq!(
            ids(&today),
            [[(Reason::Often, "a")].as_slice(), &rest].concat()
        );
        assert_eq!(
            ids(&next),
            [[(Reason::Often, "b")].as_slice(), &rest].concat()
        );
    }

    #[test]
    fn no_album_comes_twice() {
        let only = || vec![album("a", 1, Some("2026-12-10"))];
        assert_eq!(ids(&pick(only(), only(), DAY)), [(Reason::Often, "a")]);
    }

    #[test]
    fn unheard_keeps_old_and_often_played() {
        let often = vec![
            album("recent", 90, Some("2026-12-10")),
            album("old", 50, Some("2026-01-01")),
            album("older", 70, Some("2024-02-01")),
            album("edge", 60, Some("2026-06-20")),
            album("unknown", 80, None),
            album("never", 0, Some("2020-01-01")),
        ];
        let got = unheard_of(often.clone(), DAY, 10);
        let ids: Vec<&str> = got.iter().map(|album| album.id.as_str()).collect();
        // 2026-06-20 is 180 days before DAY.
        assert_eq!(ids, ["older", "edge", "old"]);
        assert_eq!(unheard_of(often, DAY, 2).len(), 2);
    }

    /// Played yesterday is not long ago, even if nothing was played before that.
    #[test]
    fn long_ago_takes_months() {
        let day = parse_day("2026-12-17").unwrap();
        let often = vec![
            album("a", 10, Some("2026-12-16T20:00:00Z")),
            album("b", 5, Some("2026-12-17T08:00:00Z")),
        ];
        let picks = pick(often, Vec::new(), day);
        assert!(picks.iter().all(|(why, _)| *why != Reason::LongAgo));
    }

    /// A new library: nothing was played yet.
    #[test]
    fn without_plays_there_is_still_one_to_discover() {
        let list = vec![album("a", 0, None), album("b", 0, None)];
        let picks = pick(list.clone(), list, DAY);
        assert_eq!(ids(&picks), [(Reason::Barely, "a")]);
        assert!(pick(Vec::new(), Vec::new(), DAY).is_empty());
    }
}
