//! The player's values as the JSON the QML pages read. Names are camelCase for QML.

use std::time::{SystemTime, UNIX_EPOCH};

use klang_player::connect::{Check, Checks, Problem};
use klang_player::{Album, Made, Song, Sound, Status};
use klang_player::{Device, HaptikStatus};
use serde_json::{Value, json};

const DAY_S: u64 = 86_400;

pub(crate) fn song(song: &Song) -> Value {
    json!({
        "id": song.id,
        "title": song.title,
        "artist": song.artist,
        "album": song.album,
        "albumId": song.album_id,
        "year": song.year,
        "genre": song.genre,
        "duration": song.duration_s,
        "bpm": song.bpm,
        "plays": song.play_count,
        "starred": song.starred,
    })
}

pub(crate) fn sound(sound: &Sound) -> Value {
    let mut value = song(&sound.song);
    value["energy"] = json!(sound.energy);
    value["valence"] = json!(sound.valence);
    value["bpm"] = json!(sound.bpm);
    value
}

pub(crate) fn album(album: &Album, songs: &[Song]) -> Value {
    json!({
        "id": album.id,
        "name": album.name,
        "artist": album.artist,
        "year": album.year,
        "genre": album.genre,
        "duration": album.duration_s,
        "plays": album.play_count,
        "lastDays": album.played.as_deref().and_then(days_since),
        "starred": album.starred,
        "songs": songs.iter().map(song).collect::<Vec<_>>(),
    })
}

fn made(made: &Made) -> Value {
    match made {
        Made::Gapless => json!({"by": "gapless"}),
        Made::Crossfade { why } => json!({"by": "crossfade", "why": why}),
        Made::Server => json!({"by": "server"}),
        Made::Here => json!({"by": "here"}),
    }
}

pub(crate) fn status(status: &Status) -> Value {
    json!({
        "song": status.song.as_ref().map(song),
        "next": status.next.as_ref().map(|(next, how)| json!({"song": song(next), "made": made(how)})),
        "position": status.position_s,
        "length": status.length_s,
        "paused": status.paused,
        "mixing": status.mixing,
        "layout": serde_json::to_value(status.layout).unwrap_or(Value::Null),
        "binaural": status.binaural,
        "haptik": status.haptik.as_ref().map(haptik),
        "voices": status.voices.iter().map(|(id, level, heard)| json!({"id": id, "level": level, "heard": heard})).collect::<Vec<_>>(),
    })
}

fn haptik(status: &HaptikStatus) -> Value {
    match status {
        HaptikStatus::Connecting => json!({"state": "connecting"}),
        HaptikStatus::Connected => json!({"state": "connected"}),
        HaptikStatus::Disconnected { why, retry_in } => {
            json!({"state": "disconnected", "why": why, "retryIn": retry_in.as_secs()})
        }
    }
}

/// The devices Intiface lists: [{index, name, now}].
pub(crate) fn devices(devices: &[Device]) -> Value {
    let devices: Vec<Value> = devices
        .iter()
        .map(|device| json!({"index": device.index, "name": device.name, "now": device.now}))
        .collect();
    Value::from(devices)
}

/// One server's answer: {state: ok|off|failed|checking, problem, detail}. The app puts
/// `problem` (missing, bad-address, unreachable, timed-out, rejected, answer) into words.
fn check(check: &Check) -> Value {
    let (problem, detail) = match check {
        Check::Ok => return json!({"state": "ok"}),
        Check::Off => return json!({"state": "off"}),
        Check::Failed(Problem::Missing) => ("missing", String::new()),
        Check::Failed(Problem::BadAddress) => ("bad-address", String::new()),
        Check::Failed(Problem::Unreachable) => ("unreachable", String::new()),
        Check::Failed(Problem::TimedOut) => ("timed-out", String::new()),
        Check::Failed(Problem::Rejected) => ("rejected", String::new()),
        Check::Failed(Problem::Answer(detail)) => ("answer", detail.clone()),
    };
    json!({"state": "failed", "problem": problem, "detail": detail})
}

/// {navidrome, audiomuse, player}: each server, and whether the player (sound device) opened.
pub(crate) fn checks(checks: &Checks, player: Option<&String>) -> Value {
    json!({
        "navidrome": check(&checks.navidrome),
        "audiomuse": check(&checks.audiomuse),
        "player": player.map_or(json!({"state": "ok"}), |why| json!({"state": "failed", "problem": "answer", "detail": why})),
    })
}

pub(crate) fn checking() -> Value {
    let asking = json!({"state": "checking"});
    json!({"navidrome": asking, "audiomuse": asking, "player": asking})
}

/// The demo has no servers to ask; only the player can fail.
pub(crate) fn demo_checks(player: Option<&String>) -> Value {
    checks(
        &Checks {
            navidrome: Check::Ok,
            audiomuse: Check::Ok,
        },
        player,
    )
}

/// Days from an ISO date (`2026-11-20` or `2026-11-20T…`) to today.
fn days_since(iso: &str) -> Option<i64> {
    let date = iso.get(..10)?;
    let mut parts = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    Some((today() - days_from_civil(year, month, day)).max(0))
}

/// Today as days since 1970-01-01. The demo can fix it with `DEMO_TODAY=YYYY-MM-DD`.
fn today() -> i64 {
    #[cfg(feature = "demo")]
    if let Some(day) = std::env::var("DEMO_TODAY")
        .ok()
        .and_then(|iso| parse_day(&iso))
    {
        return day;
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (seconds / DAY_S) as i64
}

#[cfg(feature = "demo")]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_says_whether_points_can_be_heard_binaurally() {
        let status = Status {
            binaural: true,
            ..Status::default()
        };
        assert_eq!(super::status(&status)["binaural"], true);
    }

    #[test]
    fn civil_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 11, 29), 20_786);
        assert_eq!(
            days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28),
            2
        );
    }
}
