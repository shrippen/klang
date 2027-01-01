//! What was heard when: klang keeps its own log, because Navidrome only knows the last play.
//! One YAML file, one entry per song heard: `{year, album-id, seconds, song-id, artist, at,
//! radio}`; `song-id`, `artist` and `at` are missing in older entries, `radio` wherever klang's
//! endless radio did not choose the song.

use klang_navidrome::{Album, Song};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::date::{civil_from_days, clock_today};
use crate::library::Error;

const HOUR_S: f64 = 3600.0;
const DAY_S: i64 = 86_400;
/// Of a year, the albums named at most: Bohrkern draws those from 4 % of it, never more.
const NAMED_PER_YEAR: usize = 25;
/// Of all years together, the albums named in every year they had: Echolot takes these.
const NAMED_IN_ALL: usize = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Listen {
    pub year: i32,
    pub album_id: String,
    pub seconds: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub song_id: Option<String>,
    /// As the song shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    /// Unix seconds when the song began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// Chosen by a radio or a station of klang's, which go on without end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub radio: bool,
}

impl Listen {
    /// The entry for `song`, heard for `seconds` and reported at `now` (Unix seconds).
    pub(crate) fn of(song: &Song, seconds: f64, year: i32, now: i64) -> Listen {
        // The core has no wall clock: it began `seconds` before the report, pauses aside.
        Listen {
            year,
            album_id: song.album_id.clone(),
            seconds,
            song_id: Some(song.id.clone()),
            artist: Some(song.artist.clone()),
            at: Some(now - seconds.round() as i64),
            radio: false,
        }
    }
}

/// Hours one album was heard in one year.
#[derive(Debug, Clone, PartialEq)]
pub struct YearShare {
    pub year: i32,
    pub album_id: String,
    pub hours: f64,
}

/// Why an album heard is not there to play.
#[derive(Debug, Clone, PartialEq)]
pub enum Missing {
    /// The server no longer has it.
    Gone,
    /// It could not be loaded; the text says why.
    Failed(String),
    /// No one album: the rest of a year, too small to be named.
    Others,
}

/// An album heard with its songs.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub album: Album,
    /// Best first, see `best_first`.
    pub best: Vec<Song>,
    /// In the album's own order.
    pub tracks: Vec<Song>,
}

/// One album heard in one year, with the album as the server has it now, or why not.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    pub share: YearShare,
    pub album: Result<Found, Missing>,
}

/// Where the log lives: `$XDG_DATA_HOME/klang/history.yaml`.
pub fn path() -> PathBuf {
    crate::settings::data_dir().join("history.yaml")
}

/// The log; none yet is empty. An unreadable log is an error naming the file, so the
/// person learns why the history looks empty instead of being told to listen more.
pub(crate) fn read(path: &Path) -> Result<Vec<Listen>, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    serde_norway::from_str(&text).map_err(|why| {
        let at = why
            .location()
            .map(|at| format!(" at line {}", at.line()))
            .unwrap_or_default();
        format!("history {} not readable{at}", path.display())
    })
}

/// Adds one entry at the end of the file, never rewriting what is there: a crash then
/// costs at most this entry, and an unreadable log stays for the owner to repair.
/// A log that cannot be written is only a lost entry, not a failure.
pub(crate) fn append(path: &Path, listen: Listen) {
    let Ok(item) = serde_norway::to_string(&[listen]) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(why) = append_item(path, &item) {
        log::warn!("history: {why}");
    }
}

/// `item` is a YAML list item ending in a newline. A file cut off mid-line gets a line
/// break first, so the item does not glue onto the cut.
fn append_item(path: &Path, item: &str) -> std::io::Result<()> {
    use std::fs::Permissions;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        // What someone hears is theirs alone.
        .mode(crate::settings::OWNER_ONLY)
        .open(path)?;
    // One that was there keeps the rights it had.
    file.set_permissions(Permissions::from_mode(crate::settings::OWNER_ONLY))?;
    let mut text = String::new();
    if file.metadata()?.len() > 0 {
        let mut last = [0u8];
        file.seek(SeekFrom::End(-1))?;
        file.read_exact(&mut last)?;
        if last[0] != b'\n' {
            text.push('\n');
        }
    }
    text.push_str(item);
    file.write_all(text.as_bytes())
}

/// Each entry with a time counts in the year of `years` that holds it. The window names them,
/// `[from, to)` per calendar year of its zone; the year's number is that of their middle.
pub(crate) fn dated(log: &mut [Listen], years: &[(i64, i64)]) {
    for listen in log {
        let Some(at) = listen.at else {
            continue;
        };
        if let Some((from, to)) = years.iter().find(|(from, to)| (*from..*to).contains(&at)) {
            listen.year = year_of((from + to) / 2);
        }
    }
}

/// The log summed per year and album.
pub fn shares(log: &[Listen]) -> Vec<YearShare> {
    let mut shares: Vec<YearShare> = Vec::new();
    let mut places: HashMap<(i32, &str), usize> = HashMap::new();
    for listen in log {
        let key = (listen.year, listen.album_id.as_str());
        let place = *places.entry(key).or_insert_with(|| {
            shares.push(YearShare {
                year: listen.year,
                album_id: listen.album_id.clone(),
                hours: 0.0,
            });
            shares.len() - 1
        });
        shares[place].hours += listen.seconds / HOUR_S;
    }
    shares
}

/// The `server`'s plays less what entries of `log` without a time may stand for: such an
/// entry names only its year and album, so it may be any play of those.
pub(crate) fn untaken(log: &[Listen], server: Vec<Listen>) -> Vec<Listen> {
    let mut spare: HashMap<(i32, String), f64> = HashMap::new();
    for listen in log.iter().filter(|listen| listen.at.is_none()) {
        let key = (listen.year, listen.album_id.clone());
        *spare.entry(key).or_default() += listen.seconds;
    }

    let less = |mut play: Listen| {
        let key = (play.year, play.album_id.clone());
        let Some(left) = spare.get_mut(&key) else {
            return Some(play);
        };
        let taken = play.seconds.min(*left);
        *left -= taken;
        play.seconds -= taken;
        (play.seconds > 0.0).then_some(play)
    };
    server.into_iter().filter_map(less).collect()
}

/// `shares` with the albums a mode may show: the `NAMED_PER_YEAR` most heard of each year,
/// and in every year the `NAMED_IN_ALL` most heard of all. The rest of each year is one share
/// without an album, so the year's hours stay whole.
///
/// ```text
///  2025: a 40h, b 30h, … y 2h │ z 1h, … 900 more   ──▶ a … y, "" (their sum)
/// ```
pub(crate) fn bounded(shares: Vec<YearShare>) -> Vec<YearShare> {
    let mut years: BTreeMap<i32, Vec<(&str, f64)>> = BTreeMap::new();
    let mut all: HashMap<&str, f64> = HashMap::new();
    for share in shares.iter().filter(|share| !share.album_id.is_empty()) {
        let album = share.album_id.as_str();
        years
            .entry(share.year)
            .or_default()
            .push((album, share.hours));
        *all.entry(album).or_default() += share.hours;
    }
    let in_all = most(all.into_iter().collect(), NAMED_IN_ALL);
    let mut named: HashSet<(i32, &str)> = HashSet::new();
    for (year, albums) in years {
        let top = most(albums, NAMED_PER_YEAR);
        named.extend(
            top.into_iter()
                .chain(in_all.iter().copied())
                .map(|id| (year, id)),
        );
    }

    let mut kept = Vec::new();
    let mut rest: BTreeMap<i32, f64> = BTreeMap::new();
    for share in &shares {
        if named.contains(&(share.year, share.album_id.as_str())) {
            kept.push(share.clone());
            continue;
        }
        *rest.entry(share.year).or_default() += share.hours;
    }
    kept.extend(rest.into_iter().map(|(year, hours)| YearShare {
        year,
        album_id: String::new(),
        hours,
    }));
    kept
}

/// The `count` most heard of `albums`, equals by id.
fn most(mut albums: Vec<(&str, f64)>, count: usize) -> Vec<&str> {
    albums.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    albums
        .into_iter()
        .take(count)
        .map(|album| album.0)
        .collect()
}

/// The songs of an album as a room would like them: the played ones, most played first,
/// then the tracks from the second on (the first is often an intro, so it comes last).
pub(crate) fn best_first(songs: &[Song]) -> Vec<Song> {
    let mut best: Vec<Song> = songs.iter().filter(|s| s.play_count > 0).cloned().collect();
    best.sort_by_key(|song| std::cmp::Reverse(song.play_count));

    let unplayed = songs.iter().skip(1).chain(songs.first());
    best.extend(unplayed.filter(|s| s.play_count == 0).cloned());
    best
}

/// `shares` with their albums, each album asked of `fetch` once however often it was heard.
/// An album that cannot be had stays in the list with its reason.
pub(crate) fn heard(
    shares: Vec<YearShare>,
    fetch: impl Fn(&str) -> Result<(Album, Vec<Song>), Error>,
) -> Vec<Heard> {
    let mut seen: HashMap<String, Result<Found, Missing>> = HashMap::new();
    let mut rows = Vec::with_capacity(shares.len());

    for share in shares {
        if share.album_id.is_empty() {
            let album = Err(Missing::Others);
            rows.push(Heard { share, album });
            continue;
        }
        let album = seen
            .entry(share.album_id.clone())
            .or_insert_with(|| match fetch(&share.album_id) {
                Ok((album, tracks)) => Ok(Found {
                    album,
                    best: best_first(&tracks),
                    tracks,
                }),
                Err(Error::NotFound) => Err(Missing::Gone),
                Err(why) => Err(Missing::Failed(why.to_string())),
            })
            .clone();
        rows.push(Heard { share, album });
    }
    rows
}

/// The year of `at` (Unix seconds), as `this_year` counts it.
pub(crate) fn year_of(at: i64) -> i32 {
    civil_from_days(at.div_euclid(DAY_S)).0 as i32
}

/// This year, from the clock.
pub(crate) fn this_year() -> i32 {
    civil_from_days(clock_today()).0 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listens_sum_per_year_and_album() {
        let listen = |year, album: &str, seconds| Listen {
            year,
            album_id: album.into(),
            seconds,
            song_id: None,
            artist: None,
            at: None,
            radio: false,
        };
        let log = [
            listen(2025, "a", 1800.0),
            listen(2025, "a", 1800.0),
            listen(2026, "a", 3600.0),
            listen(2025, "b", 360.0),
        ];
        let shares = shares(&log);
        assert_eq!(shares.len(), 3);
        assert_eq!(shares[0].hours, 1.0);
        assert!((shares[2].hours - 0.1).abs() < 1e-9);
    }

    fn song(id: &str, plays: u32) -> Song {
        Song {
            id: id.into(),
            play_count: plays,
            ..Song::default()
        }
    }

    fn ids(songs: &[Song]) -> Vec<&str> {
        songs.iter().map(|s| s.id.as_str()).collect()
    }

    /// Played songs by plays, then the tracks from the second on, the first last.
    #[test]
    fn best_songs_come_first() {
        let tracks = [song("t1", 0), song("t2", 1), song("t3", 5), song("t4", 0)];
        assert_eq!(ids(&best_first(&tracks)), ["t3", "t2", "t4", "t1"]);
        assert!(best_first(&[]).is_empty());
    }

    fn share(year: i32, album: &str) -> YearShare {
        YearShare {
            year,
            album_id: album.into(),
            hours: 1.0,
        }
    }

    /// A gone album and a failed one stay in the list, each with its reason, not as an
    /// album without a name; an album heard in two years is asked once.
    #[test]
    fn missing_albums_say_why() {
        let asked = std::cell::RefCell::new(Vec::new());
        let shares = vec![
            share(2024, "a"),
            share(2025, "a"),
            share(2025, "gone"),
            share(2025, "bad"),
        ];
        let rows = heard(shares, |id| {
            asked.borrow_mut().push(id.to_string());
            match id {
                "gone" => Err(Error::NotFound),
                "bad" => Err(Error::Navidrome("timed out".into())),
                _ => Ok((
                    Album {
                        id: id.into(),
                        name: "A".into(),
                        artist: "X".into(),
                        ..Album::default()
                    },
                    vec![song("t1", 0), song("t2", 3)],
                )),
            }
        });

        assert_eq!(asked.into_inner(), ["a", "gone", "bad"]);
        assert_eq!(rows.len(), 4);
        let found = rows[1].album.as_ref().expect("found");
        assert_eq!(found.album.name, "A");
        assert_eq!(ids(&found.best), ["t2", "t1"]);
        assert_eq!(ids(&found.tracks), ["t1", "t2"]);
        assert_eq!(rows[2].album, Err(Missing::Gone));
        assert_eq!(
            rows[3].album,
            Err(Missing::Failed("Navidrome: timed out".into()))
        );
    }

    #[test]
    fn the_log_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.yaml");
        append(
            &file,
            Listen {
                year: 2026,
                album_id: "a".into(),
                seconds: 200.0,
                song_id: None,
                artist: None,
                at: None,
                radio: false,
            },
        );
        append(
            &file,
            Listen {
                year: 2026,
                album_id: "b".into(),
                seconds: 100.0,
                song_id: None,
                artist: None,
                at: None,
                radio: false,
            },
        );
        assert_eq!(read(&file).unwrap().len(), 2);
    }

    fn temp_file() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.yaml");
        (dir, file)
    }

    fn listen(album: &str) -> Listen {
        Listen {
            year: 2026,
            album_id: album.into(),
            seconds: 100.0,
            song_id: None,
            artist: None,
            at: None,
            radio: false,
        }
    }

    #[test]
    fn the_log_is_its_owners_alone() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.yaml");
        append_item(&path, "- a\n").unwrap();
        let mode = || std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(), 0o600);

        // One from before klang minded.
        std::fs::set_permissions(&path, PermissionsExt::from_mode(0o644)).unwrap();
        append_item(&path, "- b\n").unwrap();
        assert_eq!(mode(), 0o600);
    }

    #[test]
    fn a_garbled_log_is_not_wiped_by_an_append() {
        let (_dir, file) = temp_file();
        let garbled = "- year: 2026\n  album-id: a\n  seco";
        std::fs::write(&file, garbled).unwrap();

        append(&file, listen("b"));

        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with(garbled), "history was rewritten: {text:?}");
        assert!(text.contains("album-id: b"));
    }

    #[test]
    fn a_garbled_log_is_reported_not_read_as_empty() {
        // An empty history would tell the person to listen more; the file is the problem.
        let (_dir, file) = temp_file();
        std::fs::write(&file, "- year: 2026\n  album-id: a\n  seco").unwrap();

        let read = read(&file);
        assert!(read.is_err(), "read as {read:?}");

        let (_dir, missing) = temp_file();
        assert_eq!(super::read(&missing), Ok(Vec::new()));
    }

    #[test]
    fn appends_keep_earlier_entries() {
        // the folder is not there yet, as after installing: `append` makes it
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("new").join("history.yaml");
        append(&file, listen("a"));
        append(&file, listen("b"));
        append(&file, listen("c"));

        let ids: Vec<String> = read(&file)
            .unwrap()
            .into_iter()
            .map(|l| l.album_id)
            .collect();
        assert_eq!(ids, ["a", "b", "c"]);
    }

    /// The person's log is their data: old entries read as before and an append leaves the
    /// old bytes as they are.
    #[test]
    fn an_old_log_is_kept_byte_for_byte() {
        let (_dir, file) = temp_file();
        let old = "# mine\n- year: 2025\n  album-id: a\n  seconds: 180.5\n";
        std::fs::write(&file, old).unwrap();

        let song = Song {
            id: "s1".into(),
            album_id: "b".into(),
            artist: "Ada".into(),
            ..Song::default()
        };
        append(&file, Listen::of(&song, 60.0, 2026, 1_000_060));

        let text = std::fs::read_to_string(&file).unwrap();
        let log = read(&file).unwrap();
        assert_eq!(&text[..old.len()], old);
        assert_eq!((log[0].at, log[0].song_id.as_deref()), (None, None));
        assert_eq!(log[1].song_id.as_deref(), Some("s1"));
        assert_eq!(log[1].artist.as_deref(), Some("Ada"));
        assert_eq!(log[1].at, Some(1_000_000));
    }

    /// Of a year only the albums a mode can draw are named, the rest is one row.
    #[test]
    fn the_small_albums_of_a_year_become_one_row() {
        let mut shares: Vec<YearShare> = (0..300)
            .map(|n| YearShare {
                hours: f64::from(300 - n),
                ..share(2024, &format!("a{n:03}"))
            })
            .collect();
        // Small in each year and among the most in all.
        for year in 2000..2024 {
            shares.push(YearShare {
                hours: 40.0,
                ..share(year, "a299")
            });
        }
        let total = |shares: &[YearShare]| shares.iter().map(|s| s.hours).sum::<f64>();
        let before = total(&shares);

        let bounded = bounded(shares);

        assert_eq!(total(&bounded), before);
        let of_2024: Vec<&YearShare> = bounded.iter().filter(|s| s.year == 2024).collect();
        assert_eq!(
            of_2024.len(),
            NAMED_PER_YEAR + 2,
            "the top ones, a299, the rest"
        );
        assert_eq!(of_2024.iter().filter(|s| s.album_id.is_empty()).count(), 1);
        assert!(of_2024.iter().any(|s| s.album_id == "a299"));
        assert!(
            bounded
                .iter()
                .any(|s| s.year == 2000 && s.album_id == "a299")
        );
    }
}
