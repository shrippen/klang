//! What the load of "Listening history" brings.

use klang_player::{Diary, DiaryDay, DiarySong, Run, RunKind};

use super::*;

pub(super) fn diary_case() -> Case {
    let day = DiaryDay {
        from: 3600,
        runs: vec![Run {
            kind: RunKind::Radio,
            songs: vec![DiarySong {
                song: song("s1"),
                at: 3700,
            }],
        }],
    };
    let diary = Diary {
        days: vec![day],
        missing: None,
        ..Diary::default()
    };
    let nothing = Diary::default();
    let told = told(
        "diary",
        views::diary(&diary),
        views::diary(&Diary::default()),
    );
    let full = Ok(Brought::diary(diary));
    let mut case = case(Kind::Diary, full, Ok(Brought::diary(nothing)), told);
    case.songs = &["s1"];
    case.hearts = &["s1"];
    case
}
