//! What the load of the listening history brings.

use klang_player::history::{Found, Heard, Missing, YearShare};
use klang_player::{HeardBy, History};

use super::*;

pub(super) fn history_case() -> Case {
    let row = |album| Heard {
        share: YearShare {
            year: 2025,
            album_id: "al1".into(),
            hours: 1.0,
        },
        album,
    };
    let found = Found {
        album: album("al1"),
        best: vec![song("s1")],
        tracks: vec![song("s1"), song("s2")],
    };
    let history = |rows| History {
        rows,
        by: HeardBy::Plain,
        unread: 2,
    };
    let rows = vec![row(Ok(found)), row(Err(Missing::Gone))];
    let json = views::history(&history(rows.clone()));
    let full = Ok(Brought::history(history(rows)));
    let empty = Ok(Brought::history(history(Vec::new())));
    let told = told("history", json, views::history(&history(Vec::new())));
    Case {
        songs: &SONGS,
        ..case(Kind::History, full, empty, told)
    }
}
