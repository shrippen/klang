//! The listening history day by day: klang's log and the server's plays as one, put into
//! days, albums heard in one go and stretches of radio. Pure.
//!
//! ```text
//!  log      a 10:00   b 10:04            c 11:00
//!  server   a 10:03   b 10:07   d 10:30            a, b again: within 2 min of the log's end
//!  merged   a         b         d        c
//!  days     the caller's spans, newest first; within one:
//!           album (3 or more in a row) │ radio (chosen by klang) │ single songs
//! ```

use std::collections::HashMap;

use klang_navidrome::{Scrobbled, Song};

use crate::core::plays;
use crate::history::Listen;

/// How far the server's time may lie from the end klang logged for the same play.
pub(crate) const SAME_PLAY_S: i64 = 120;
/// How much more than a song's length the parts of one play of it may add up to: the log's
/// seconds are measured, the length is rounded.
const TAKEN_UP_SLACK_S: f64 = 5.0;
/// Songs of one album in a row from which on they are told as the album.
const ALBUM_RUN: usize = 3;

/// One play of the merged history.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Play {
    pub(crate) song_id: String,
    /// The album klang logged; none for a play only the server knows.
    pub(crate) album_id: Option<String>,
    /// Unix seconds.
    pub(crate) at: i64,
    /// Seconds heard by klang's log; none where the server counted the play.
    pub(crate) heard_s: Option<f64>,
    radio: bool,
}

/// A song heard, and when (Unix seconds).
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

/// Why only klang's log is to be seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnlyKlang {
    /// Navidrome before 0.64 does not tell.
    TooOld,
    /// The sign-in would send the password to this address over http, and nobody said yes.
    Plain(String),
    /// It did not answer; the text says why.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Diary {
    /// Newest first; a day without a play is left out.
    pub days: Vec<DiaryDay>,
    pub only_klang: Option<OnlyKlang>,
}

/// klang's log and the server's plays, oldest first. A song klang was quit in and took up
/// again is two entries in a row and one play. A server play of the same song within
/// `SAME_PLAY_S` of an entry's end is that entry again: one for one, in the order of both, and
/// klang's is kept. Entries without a time or a song id cannot be shown and are left out.
pub(crate) fn merge(
    log: &[Listen],
    server: &[Scrobbled],
    songs: &HashMap<String, Song>,
) -> Vec<Play> {
    let (mut plays, ends): (Vec<Play>, Vec<i64>) = own(log, songs).into_iter().unzip();
    // Per song: the ends of klang's entries not yet matched, with their place in `plays`.
    let mut open: HashMap<String, Vec<(i64, usize)>> = HashMap::new();
    for (i, (play, end)) in plays.iter().zip(ends).enumerate() {
        open.entry(play.song_id.clone()).or_default().push((end, i));
    }

    let mut server: Vec<&Scrobbled> = server.iter().collect();
    server.sort_by_key(|one| one.at);
    for one in server {
        let ends = open.entry(one.song_id.clone()).or_default();
        let first = ends
            .iter()
            .position(|end| (one.at - end.0).abs() <= SAME_PLAY_S);
        match first {
            // The server counted it: shown however short klang's part was.
            Some(i) => plays[ends.remove(i).1].heard_s = None,
            None => plays.push(Play {
                song_id: one.song_id.clone(),
                album_id: None,
                at: one.at,
                heard_s: None,
                radio: false,
            }),
        }
    }

    plays.sort_by_key(|play| play.at);
    plays
}

/// klang's own plays with the second each ended, oldest first. Entries of one song in a row
/// that together are no longer than it are one: `a 120 s, a 80 s` of a song of 200 s.
fn own(log: &[Listen], songs: &HashMap<String, Song>) -> Vec<(Play, i64)> {
    let mut log: Vec<&Listen> = log.iter().collect();
    log.sort_by_key(|listen| listen.at);

    let mut plays: Vec<(Play, i64)> = Vec::new();
    for listen in log {
        let (Some(at), Some(id)) = (listen.at, &listen.song_id) else {
            continue;
        };
        let end = at + listen.seconds.round() as i64;
        let length_s = songs.get(id).map_or(0, |song| song.duration_s);
        if let Some((play, ended)) = plays.last_mut() {
            let heard = play.heard_s.unwrap_or(0.0) + listen.seconds;
            let fits = length_s > 0 && heard <= f64::from(length_s) + TAKEN_UP_SLACK_S;
            if play.song_id == *id && fits {
                play.heard_s = Some(heard);
                *ended = end;
                continue;
            }
        }
        let play = Play {
            song_id: id.clone(),
            album_id: Some(listen.album_id.clone()),
            at,
            heard_s: Some(listen.seconds),
            radio: listen.radio,
        };
        plays.push((play, end));
    }
    plays
}

/// `plays` (oldest first) with their songs, by day. `spans` are the days as `(from, to)`,
/// newest first: the window knows the zone. A play whose song is not in `songs`, or that
/// klang alone knows and that was skipped (the scrobble's rule), is left out.
pub(crate) fn days(
    plays: &[Play],
    songs: &HashMap<String, Song>,
    spans: &[(i64, i64)],
) -> Vec<DiaryDay> {
    let day = |&(from, to): &(i64, i64)| {
        let heard = plays.iter().filter(|play| (from..to).contains(&play.at));
        let shown: Vec<(&Play, &Song)> = heard
            .filter_map(|play| Some((play, songs.get(&play.song_id)?)))
            .filter(|(play, song)| counted(play, song))
            .collect();
        let mut runs = runs(&shown);
        runs.reverse();
        (!runs.is_empty()).then_some(DiaryDay { from, runs })
    };
    spans.iter().filter_map(day).collect()
}

fn counted(play: &Play, song: &Song) -> bool {
    play.heard_s
        .is_none_or(|heard| plays(heard, song.duration_s))
}

/// The plays of one day, oldest first, put together.
fn runs(day: &[(&Play, &Song)]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut rest = day;
    while let Some(&(first, song)) = rest.first() {
        let (kind, length) = if first.radio {
            (
                RunKind::Radio,
                rest.iter().take_while(|(p, _)| p.radio).count(),
            )
        } else {
            let same =
                |(play, other): &&(&Play, &Song)| !play.radio && other.album_id == song.album_id;
            let album = rest.iter().take_while(same).count();
            match !song.album_id.is_empty() && album >= ALBUM_RUN {
                true => (RunKind::Album, album),
                false => (RunKind::Song, 1),
            }
        };
        let (run, after) = rest.split_at(length);
        runs.push(Run {
            kind,
            songs: run
                .iter()
                .map(|(play, song)| DiarySong {
                    song: (*song).clone(),
                    at: play.at,
                })
                .collect(),
        });
        rest = after;
    }
    runs
}

#[cfg(test)]
mod tests;
