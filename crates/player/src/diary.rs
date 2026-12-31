//! The listening history day by day: the plays the server counted, put into days, albums heard
//! in one go and stretches of radio. klang's log only says which of them a radio chose. Pure.
//!
//! ```text
//!  server   a 10:03   b 10:07   d 10:30     every one is shown, none other
//!  log      a ends 10:02, radio             ──▶ a is labelled radio
//!  days     the caller's spans, newest first; within one:
//!           album (3 or more in a row) │ radio (chosen by klang) │ single songs
//! ```

use std::collections::HashMap;

use klang_navidrome::{Scrobbled, Song};

use crate::history::Listen;

/// How far the server's time may lie from the end klang logged for the same play. klang tells
/// the server as a song ends or is cut, and Navidrome notes that moment.
const SAME_PLAY_S: i64 = 120;
/// Songs of one album in a row from which on they are told as the album.
const ALBUM_RUN: usize = 3;

/// A song heard, and when: Unix seconds as the server has it. That is what the app that
/// played it said (often when the song began), else when it told (klang: at the end).
#[derive(Debug, Clone, PartialEq)]
pub struct DiarySong {
    pub song: Song,
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Song,
    Album,
    Radio,
}

/// Plays that belong together, in the order heard; one for `RunKind::Song`.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub kind: RunKind,
    pub songs: Vec<DiarySong>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiaryDay {
    /// The day's start as the caller gave it.
    pub from: i64,
    /// Newest first.
    pub runs: Vec<Run>,
}

/// Why the server's plays cannot be asked for at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoHistory {
    /// Navidrome before 0.64 does not tell.
    TooOld,
    /// The sign-in would send the password to this address over http, and nobody said yes.
    Plain(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Diary {
    /// Newest first; a day without a play is left out.
    pub days: Vec<DiaryDay>,
    pub missing: Option<NoHistory>,
    /// Songs counted that did not come: asking again may bring them.
    pub unread: usize,
    /// Songs counted that the server does not give: gone, or not shared with this person.
    pub gone: usize,
}

/// One play of the server with its song, and whether a radio chose it.
struct Play {
    heard: DiarySong,
    radio: bool,
}

/// The server's plays by day. `spans` are the days as `(from, to)`, newest first: the window
/// knows the zone. A play whose song is not in `songs` (the server no longer has it) is left
/// out.
pub(crate) fn days(
    server: &[Scrobbled],
    log: &[Listen],
    songs: &HashMap<String, Song>,
    spans: &[(i64, i64)],
) -> Vec<DiaryDay> {
    let radio = radio_ends(log);
    let mut counted: Vec<&Scrobbled> = server.iter().collect();
    counted.sort_by_key(|one| one.at);

    let day = |&(from, to): &(i64, i64)| {
        let inside = counted.iter().filter(|one| (from..to).contains(&one.at));
        let heard: Vec<Play> = inside
            .filter_map(|one| {
                let song = songs.get(&one.song_id)?.clone();
                let ends = radio.get(one.song_id.as_str());
                let near = |end: &i64| (one.at - end).abs() <= SAME_PLAY_S;
                Some(Play {
                    heard: DiarySong { song, at: one.at },
                    radio: ends.is_some_and(|ends| ends.iter().any(near)),
                })
            })
            .collect();
        let mut runs = runs(&heard);
        runs.reverse();
        (!runs.is_empty()).then_some(DiaryDay { from, runs })
    };
    spans.iter().filter_map(day).collect()
}

/// Per song: when the plays a radio chose ended, by klang's log.
fn radio_ends(log: &[Listen]) -> HashMap<&str, Vec<i64>> {
    let mut ends: HashMap<&str, Vec<i64>> = HashMap::new();
    for listen in log.iter().filter(|listen| listen.radio) {
        let (Some(at), Some(id)) = (listen.at, &listen.song_id) else {
            continue;
        };
        ends.entry(id)
            .or_default()
            .push(at + listen.seconds.round() as i64);
    }
    ends
}

/// The plays of one day, oldest first, put together.
fn runs(day: &[Play]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut rest = day;
    while let Some(first) = rest.first() {
        let album_id = &first.heard.song.album_id;
        let (kind, length) = if first.radio {
            (RunKind::Radio, rest.iter().take_while(|p| p.radio).count())
        } else {
            let same = |play: &&Play| !play.radio && play.heard.song.album_id == *album_id;
            let album = rest.iter().take_while(same).count();
            match !album_id.is_empty() && album >= ALBUM_RUN {
                true => (RunKind::Album, album),
                false => (RunKind::Song, 1),
            }
        };
        let (run, after) = rest.split_at(length);
        runs.push(Run {
            kind,
            songs: run.iter().map(|play| play.heard.clone()).collect(),
        });
        rest = after;
    }
    runs
}

#[cfg(test)]
mod tests;
