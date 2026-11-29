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

pub(crate) fn read(path: &Path) -> Vec<Listen> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_norway::from_str(&text).ok())
        .unwrap_or_default()
}

/// Adds one entry. A log that cannot be written is only a lost entry, not a failure.
pub(crate) fn append(path: &Path, listen: Listen) {
    let mut log = read(path);
    log.push(listen);
    let Ok(text) = serde_norway::to_string(&log) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(why) = std::fs::write(path, text) {
        log::warn!("history: {why}");
    }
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
        assert_eq!(read(&file).len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
