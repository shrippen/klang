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

use std::collections::{BTreeMap, HashMap};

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

/// klang's log and the server's plays, oldest first. A song taken up where it was left is one
/// play with what was heard before. A server play of the same song within `SAME_PLAY_S` of an
/// entry's end is that entry again (`pairs`), and klang's is kept. Entries without a time or a
/// song id cannot be shown and are left out.
pub(crate) fn merge(
    log: &[Listen],
    server: &[Scrobbled],
    songs: &HashMap<String, Song>,
) -> Vec<Play> {
    let (mut plays, ends): (Vec<Play>, Vec<i64>) = own(log, songs).into_iter().unzip();
    // Per song: the ends of klang's entries with their place in `plays`, and the server's times.
    let mut logged: HashMap<String, Vec<(i64, usize)>> = HashMap::new();
    for (i, (play, end)) in plays.iter().zip(ends).enumerate() {
        logged
            .entry(play.song_id.clone())
            .or_default()
            .push((end, i));
    }
    let mut counted: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
    for one in server {
        counted.entry(&one.song_id).or_default().push(one.at);
    }

    for (id, mut times) in counted {
        let mut ours = logged.remove(id).unwrap_or_default();
        ours.sort_unstable();
        times.sort_unstable();
        let ends: Vec<i64> = ours.iter().map(|one| one.0).collect();
        let mut taken = vec![false; times.len()];
        for (end, time) in pairs(&ends, &times) {
            // The server counted it: shown however short klang's part was.
            plays[ours[end].1].heard_s = None;
            taken[time] = true;
        }
        let alone = times.into_iter().zip(taken).filter(|one| !one.1);
        plays.extend(alone.map(|(at, _)| Play {
            song_id: id.to_string(),
            album_id: None,
            at,
            heard_s: None,
            radio: false,
        }));
    }

    plays.sort_by_key(|play| play.at);
    plays
}

/// Which of the server's `times` of a song each of klang's `ends` is, as `(end, time)`
/// places; both ascending. Each in one pair at most, none crossing another, none more than
/// `SAME_PLAY_S` apart: as many pairs as that allows, and of those the nearest in sum.
///
/// ```text
///  ends   20          135        ends   200   400   600
///                     │ 0 s                 ╲     ╲     ╲  each 101 s off: three pairs
///  times              135        times        301   501   701
/// ```
fn pairs(ends: &[i64], times: &[i64]) -> Vec<(usize, usize)> {
    // `best[i][j]`: the pairs of `ends[i..]` and `times[j..]`, and their distances, negated.
    let mut best = vec![vec![(0, 0); times.len() + 1]; ends.len() + 1];
    let paired = |best: &[Vec<(usize, i64)>], i: usize, j: usize| {
        let off = (times[j] - ends[i]).abs();
        let (count, sum) = best[i + 1][j + 1];
        (off <= SAME_PLAY_S).then_some((count + 1, sum - off))
    };
    for i in (0..ends.len()).rev() {
        for j in (0..times.len()).rev() {
            let passed = best[i + 1][j].max(best[i][j + 1]);
            best[i][j] = paired(&best, i, j).map_or(passed, |pair| pair.max(passed));
        }
    }

    let mut chosen = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < ends.len() && j < times.len() {
        if paired(&best, i, j) == Some(best[i][j]) {
            chosen.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[i + 1][j] == best[i][j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    chosen
}

/// klang's own plays with the second each ended, oldest first. A resumed entry goes on the
/// last one of its song before it, whatever came between, if both fit into the song once:
/// they are one play, standing where the later part was heard.
fn own(log: &[Listen], songs: &HashMap<String, Song>) -> Vec<(Play, i64)> {
    let mut log: Vec<&Listen> = log.iter().collect();
    log.sort_by_key(|listen| listen.at);

    let mut plays: Vec<(Play, i64)> = Vec::new();
    for listen in log {
        let (Some(at), Some(id)) = (listen.at, &listen.song_id) else {
            continue;
        };
        let mut play = Play {
            song_id: id.clone(),
            album_id: Some(listen.album_id.clone()),
            at,
            heard_s: Some(listen.seconds),
            radio: listen.radio,
        };
        let length_s = songs.get(id).map_or(0, |song| song.duration_s);
        let before = plays.iter().rposition(|(one, _)| one.song_id == *id);
        if let Some(before) = before.filter(|_| listen.resumed && length_s > 0) {
            let heard = plays[before].0.heard_s.unwrap_or(0.0) + listen.seconds;
            if heard <= f64::from(length_s) + TAKEN_UP_SLACK_S {
                plays.remove(before);
                play.heard_s = Some(heard);
            }
        }
        plays.push((play, at + listen.seconds.round() as i64));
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
