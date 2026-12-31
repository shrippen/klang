//! What "Listening history" gets: days, within them runs of songs.

use klang_player::{Diary, DiaryDay, DiarySong, NoHistory, Run, RunKind};
use serde_json::{Value, json};

/// {days: [{from, runs: [{kind: "song"|"album"|"radio", songs: [song + at]}]}], missing,
/// unread, gone}.
/// Days and runs come newest first, a run's songs as heard; times are Unix seconds.
/// `missing` is null, or why there are no days: {why: "tooOld"|"plain", detail}, the address
/// for `plain`. `unread` songs did not come, `gone` ones the server no longer has.
pub(crate) fn diary(diary: &Diary) -> Value {
    json!({
        "days": diary.days.iter().map(day).collect::<Vec<_>>(),
        "missing": diary.missing.as_ref().map(missing),
        "unread": diary.unread,
        "gone": diary.gone,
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

fn missing(why: &NoHistory) -> Value {
    let (why, detail) = match why {
        NoHistory::TooOld => ("tooOld", ""),
        NoHistory::Plain(address) => ("plain", address.as_str()),
    };
    json!({"why": why, "detail": detail})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_that_are_not_in_the_list_are_counted() {
        let short = Diary {
            unread: 2,
            gone: 1,
            ..Diary::default()
        };
        let told = diary(&short);
        assert_eq!((&told["unread"], &told["gone"]), (&json!(2), &json!(1)));
    }
}
