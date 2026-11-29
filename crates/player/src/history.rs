//! What was heard when: klang keeps its own log, because Navidrome only knows the last play.
//! One YAML file, one entry per song heard: `{year, album-id, seconds}`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const DAY_S: u64 = 86_400;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Listen {
    pub year: i32,
    pub album_id: String,
    pub seconds: f64,
}

/// Hours one album was heard in one year.
#[derive(Debug, Clone, PartialEq)]
pub struct YearShare {
    pub year: i32,
    pub album_id: String,
    pub hours: f64,
}

/// Where the log lives: `$XDG_DATA_HOME/klang/history.yaml`.
pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("klang").join("history.yaml")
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
    use std::io::{Read, Seek, SeekFrom, Write};

    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)?;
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

/// The log summed per year and album.
pub fn shares(log: &[Listen]) -> Vec<YearShare> {
    let mut shares: Vec<YearShare> = Vec::new();
    for listen in log {
        let found = shares
            .iter_mut()
            .find(|share| share.year == listen.year && share.album_id == listen.album_id);
        match found {
            Some(share) => share.hours += listen.seconds / 3600.0,
            None => shares.push(YearShare {
                year: listen.year,
                album_id: listen.album_id.clone(),
                hours: listen.seconds / 3600.0,
            }),
        }
    }
    shares
}

/// This year, from the clock.
pub(crate) fn this_year() -> i32 {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / DAY_S)
        .unwrap_or(0);
    year_of(days as i64)
}

/// The civil year of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn year_of(days: i64) -> i32 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_from_day_counts() {
        assert_eq!(year_of(0), 1970);
        assert_eq!(year_of(365), 1971);
        // 2026-11-29
        assert_eq!(year_of(20_786), 2026);
        // 2024-12-31 and 2025-01-01
        assert_eq!(year_of(20_088), 2024);
        assert_eq!(year_of(20_089), 2025);
    }

    #[test]
    fn listens_sum_per_year_and_album() {
        let listen = |year, album: &str, seconds| Listen {
            year,
            album_id: album.into(),
            seconds,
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

    #[test]
    fn the_log_round_trips() {
        let dir = std::env::temp_dir().join(format!("klang-history-{}", std::process::id()));
        let file = dir.join("history.yaml");
        append(
            &file,
            Listen {
                year: 2026,
                album_id: "a".into(),
                seconds: 200.0,
            },
        );
        append(
            &file,
            Listen {
                year: 2026,
                album_id: "b".into(),
                seconds: 100.0,
            },
        );
        assert_eq!(read(&file).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn temp_file(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("klang-history-{name}-{}", std::process::id()));
        let file = dir.join("history.yaml");
        (dir, file)
    }

    fn listen(album: &str) -> Listen {
        Listen {
            year: 2026,
            album_id: album.into(),
            seconds: 100.0,
        }
    }

    #[test]
    fn a_garbled_log_is_not_wiped_by_an_append() {
        let (dir, file) = temp_file("garbled");
        std::fs::create_dir_all(&dir).unwrap();
        let garbled = "- year: 2026\n  album-id: a\n  seco";
        std::fs::write(&file, garbled).unwrap();

        append(&file, listen("b"));

        let text = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        assert!(text.starts_with(garbled), "history was rewritten: {text:?}");
        assert!(text.contains("album-id: b"));
    }

    #[test]
    fn a_garbled_log_is_reported_not_read_as_empty() {
        // An empty history would tell the person to listen more; the file is the problem.
        let (dir, file) = temp_file("unreadable");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "- year: 2026\n  album-id: a\n  seco").unwrap();

        let read = read(&file);
        let _ = std::fs::remove_dir_all(dir);
        assert!(read.is_err(), "read as {read:?}");

        let (_, missing) = temp_file("missing");
        assert_eq!(super::read(&missing), Ok(Vec::new()));
    }

    #[test]
    fn appends_keep_earlier_entries() {
        let (dir, file) = temp_file("keep");
        append(&file, listen("a"));
        append(&file, listen("b"));
        append(&file, listen("c"));

        let ids: Vec<String> = read(&file)
            .unwrap()
            .into_iter()
            .map(|l| l.album_id)
            .collect();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(ids, ["a", "b", "c"]);
    }
}
