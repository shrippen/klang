//! What "Listening history" gets: days, within them runs of songs.

use klang_player::{Diary, DiaryDay, DiarySong, OnlyKlang, Run, RunKind};
use serde_json::{Value, json};

/// {days: [{from, runs: [{kind: "song"|"album"|"radio", songs: [song + at]}]}], onlyKlang}.
/// Days and runs come newest first, a run's songs as heard; times are Unix seconds.
/// `onlyKlang` is null, or {why: "tooOld"|"plain"|"failed", detail}: the address for `plain`,
/// the reason for `failed`.
pub(crate) fn diary(diary: &Diary) -> Value {
    json!({
        "days": diary.days.iter().map(day).collect::<Vec<_>>(),
        "onlyKlang": diary.only_klang.as_ref().map(only_klang),
    })
}

fn day(day: &DiaryDay) -> Value {
    json!({"from": day.from, "runs": day.runs.iter().map(run).collect::<Vec<_>>()})
}

fn run(run: &Run) -> Value {
    let kind = match run.kind {
        RunKind::Song => "song",
        RunKind::Album => "album",
        RunKind::Radio => "radio",
    };
    json!({"kind": kind, "songs": run.songs.iter().map(heard).collect::<Vec<_>>()})
}

fn heard(heard: &DiarySong) -> Value {
    let mut song = super::song(&heard.song);
    song["at"] = json!(heard.at);
    song
}

fn only_klang(why: &OnlyKlang) -> Value {
    let (why, detail) = match why {
        OnlyKlang::TooOld => ("tooOld", ""),
        OnlyKlang::Plain(address) => ("plain", address.as_str()),
        OnlyKlang::Failed(reason) => ("failed", reason.as_str()),
    };
    json!({"why": why, "detail": detail})
}
