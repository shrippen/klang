//! The player's values as the JSON the QML pages read. Names are camelCase for QML.

use klang_player::connect::{Check, Checks, Problem};
use klang_player::{Album, Made, Song, Sound, Status, days_from_civil, today};
use klang_player::{Device, HaptikStatus};
use serde_json::{Value, json};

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
        Made::Server {
            style,
            tempo_from,
            tempo_to,
        } => json!({
            "by": "server",
            "style": style.name(),
            "tempoFrom": tempo_from,
            "tempoTo": tempo_to,
        }),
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

#[cfg(test)]
mod tests {
    use klang_player::FadeStyle;

    use super::*;

    #[test]
    fn a_server_mix_reports_its_style_and_tempos() {
        let how = Made::Server {
            style: FadeStyle::EqBlend,
            tempo_from: Some(124.3),
            tempo_to: None,
        };
        assert_eq!(
            super::made(&how),
            json!({"by": "server", "style": "eq_blend", "tempoFrom": 124.3, "tempoTo": null})
        );
    }

    #[test]
    fn the_status_says_whether_points_can_be_heard_binaurally() {
        let status = Status {
            binaural: true,
            ..Status::default()
        };
        assert_eq!(super::status(&status)["binaural"], true);
    }
}
