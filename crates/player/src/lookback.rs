//! "Looking back": what was heard between two moments, worked out from klang's log.
//!
//! ```text
//!  log ──tally──▶ ids with plays and seconds, hour buckets ──resolve──▶ LookBack
//!                 (pure)                                    (one request per album shown)
//! ```
//!
//! Only entries with a time count. Times are Unix seconds: the window knows the zone.

use std::collections::HashMap;

use klang_navidrome::{Album, Song};

use crate::history::Listen;
use crate::library::Error;

/// Songs and artists of a span that are named, the most heard ones.
const SONGS: usize = 100;
const ARTISTS: usize = 30;
const HOUR_S: i64 = 3600;

/// What was heard from `from` up to `to`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookBack {
    pub from: i64,
    pub to: i64,
    /// Most played first, at most 100; one the server no longer has is left out.
    pub songs: Vec<HeardSong>,
    /// Longest heard first, at most 30.
    pub artists: Vec<HeardArtist>,
    /// One per hour with any listening, oldest first.
    pub hours: Vec<HeardHour>,
    /// The oldest time in the whole log.
    pub first: Option<i64>,
    /// Different songs heard, also those not in `songs`.
    pub song_count: usize,
    /// Seconds heard in the span as long just before; none unless the log covers it all.
    pub before: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeardSong {
    pub song: Song,
    pub plays: u32,
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeardArtist {
    /// "" if the server no longer has any of the songs heard, or was not asked.
    pub id: String,
    pub name: String,
    pub plays: u32,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardHour {
    /// When the hour began.
    pub at: i64,
    pub seconds: f64,
}

/// Plays and seconds of one song or artist.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ranked {
    /// The song's id, or the artist's name.
    key: String,
    /// The album to ask for it; an artist's: of the song heard longest.
    album_id: String,
    plays: u32,
    seconds: f64,
}

/// The log's side of a `LookBack`: ids only, all of them, best first.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    from: i64,
    to: i64,
    songs: Vec<Ranked>,
    artists: Vec<Ranked>,
    hours: Vec<HeardHour>,
    first: Option<i64>,
    before: Option<f64>,
}

pub(crate) fn tally(log: &[Listen], from: i64, to: i64) -> Tally {
    let timed = || log.iter().filter_map(|l| Some((l.at?, l)));
    let first = timed().map(|(at, _)| at).min();

    let mut songs: HashMap<&str, Ranked> = HashMap::new();
    let mut artists: HashMap<&str, Ranked> = HashMap::new();
    let mut hours: HashMap<i64, f64> = HashMap::new();
    for (at, listen) in timed().filter(|(at, _)| (from..to).contains(at)) {
        *hours.entry(at - at.rem_euclid(HOUR_S)).or_default() += listen.seconds;
        if let Some(id) = &listen.song_id {
            count(&mut songs, id, listen);
        }
        if let Some(name) = listen.artist.as_deref().filter(|name| !name.is_empty()) {
            count(&mut artists, name, listen);
        }
    }

    let mut hours: Vec<HeardHour> = hours
        .into_iter()
        .map(|(at, seconds)| HeardHour { at, seconds })
        .collect();
    hours.sort_by_key(|hour| hour.at);

    Tally {
        from,
        to,
        songs: ranked(songs, |a, b| {
            b.plays.cmp(&a.plays).then(b.seconds.total_cmp(&a.seconds))
        }),
        artists: ranked(artists, |a, b| b.seconds.total_cmp(&a.seconds)),
        hours,
        first,
        before: before(log, from, to, first),
    }
}

fn count<'a>(into: &mut HashMap<&'a str, Ranked>, key: &'a str, listen: &Listen) {
    let entry = into.entry(key).or_insert_with(|| Ranked {
        key: key.to_string(),
        album_id: listen.album_id.clone(),
        plays: 0,
        seconds: 0.0,
    });
    entry.plays += 1;
    entry.seconds += listen.seconds;
}

/// Best first; equals by name, so that the same log always reads the same.
fn ranked(
    of: HashMap<&str, Ranked>,
    by: impl Fn(&Ranked, &Ranked) -> std::cmp::Ordering,
) -> Vec<Ranked> {
    let mut list: Vec<Ranked> = of.into_values().collect();
    list.sort_by(|a, b| by(a, b).then_with(|| a.key.cmp(&b.key)));
    list
}

/// Seconds of the span as long as `from..to` just before it.
fn before(log: &[Listen], from: i64, to: i64, first: Option<i64>) -> Option<f64> {
    let start = from.saturating_sub(to.saturating_sub(from));
    if from <= 0 || first? > start {
        return None;
    }
    let span = log
        .iter()
        .filter(|l| l.at.is_some_and(|at| (start..from).contains(&at)));
    Some(span.map(|l| l.seconds).sum())
}

type Tracks = HashMap<String, Vec<Song>>;

/// `tally` with the titles of the `named` best songs: each album is asked of `fetch` once. A
/// gone album or song is left out; any other failure is the whole load's. With 0 nothing is
/// asked: the artists then have their names from the log, but no id.
pub(crate) fn resolve(
    tally: Tally,
    named: usize,
    fetch: impl Fn(&str) -> Result<(Album, Vec<Song>), Error>,
) -> Result<LookBack, Error> {
    let mut asked = Tracks::new();
    let song_count = tally.songs.len();

    let mut songs = Vec::new();
    for ranked in &tally.songs {
        if songs.len() == named.min(SONGS) {
            break;
        }
        let tracks = tracks(&mut asked, &ranked.album_id, &fetch)?;
        if let Some(song) = tracks.iter().find(|song| song.id == ranked.key) {
            songs.push(HeardSong {
                song: song.clone(),
                plays: ranked.plays,
                seconds: ranked.seconds,
            });
        }
    }

    let mut artists = Vec::new();
    for ranked in tally.artists.into_iter().take(ARTISTS) {
        let id = match named {
            0 => String::new(),
            _ => artist_id(tracks(&mut asked, &ranked.album_id, &fetch)?, &ranked.key),
        };
        artists.push(HeardArtist {
            id,
            name: ranked.key,
            plays: ranked.plays,
            seconds: ranked.seconds,
        });
    }

    Ok(LookBack {
        from: tally.from,
        to: tally.to,
        songs,
        artists,
        hours: tally.hours,
        first: tally.first,
        song_count,
        before: tally.before,
    })
}

/// The album's songs, from `asked` if it was asked before; a gone one has none.
fn tracks<'a>(
    asked: &'a mut Tracks,
    album_id: &str,
    fetch: &impl Fn(&str) -> Result<(Album, Vec<Song>), Error>,
) -> Result<&'a [Song], Error> {
    if !asked.contains_key(album_id) {
        let tracks = match fetch(album_id) {
            Ok((_, tracks)) => tracks,
            Err(Error::NotFound) => Vec::new(),
            Err(why) => return Err(why),
        };
        asked.insert(album_id.to_string(), tracks);
    }
    Ok(asked.get(album_id).map_or(&[], Vec::as_slice))
}

/// The id of the artist called `name`, from their songs.
fn artist_id(tracks: &[Song], name: &str) -> String {
    let song = tracks.iter().find(|song| song.artist == name);
    let person = song.and_then(|song| {
        let people = || song.artists.iter().chain(&song.album_artists);
        people()
            .find(|p| p.name == name)
            .or_else(|| people().next())
    });
    person.map(|p| p.id.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
