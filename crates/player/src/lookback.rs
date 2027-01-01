//! "Looking back": what was heard between two moments, worked out from klang's log and the
//! plays the server counted beside it.
//!
//! ```text
//!  log ─────────────────┐
//!  server's plays that  ├─merged─tally─▶ ids with plays and seconds, hour buckets
//!  the log lacks ───────┘        (pure)                 │
//!                                     resolve (one request per album shown) ─▶ LookBack
//! ```
//!
//! Only entries with a time count. Times are Unix seconds: the window knows the zone.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use klang_navidrome::{Album, Scrobbled, Song};

use crate::history::{self, Listen};
use crate::library::Error;

/// Of each kind at most this many are named.
const MOST_NAMED: usize = 100;
/// How many are tried for each one named: those the server no longer has are passed over,
/// but a library built anew must not cost a request per album ever heard.
const TRIES: usize = 3;
/// Albums failing in a row after which the server counts as gone: each may take until the
/// time limit.
const MOST_FAILED: usize = 3;
const HOUR_S: i64 = 3600;

/// Whose plays a `LookBack` counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeardBy {
    /// The server's, from every program, and what only klang knows.
    Navidrome,
    /// klang's log alone: Navidrome before 0.64 does not tell its plays,
    TooOld,
    /// or the sign-in for them over http has no yes,
    Plain,
    /// or the server lists none,
    Empty,
    /// or it does not answer in time,
    Away,
    /// or refuses the sign-in,
    Refused,
    /// or `/api` is closed to klang,
    Closed,
    /// or its list could not be read otherwise.
    #[default]
    Unread,
}

/// Hours per year and album for the modes, and whose plays they are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct History<Row> {
    pub rows: Vec<Row>,
    pub by: HeardBy,
    /// Plays left out because their songs did not come: asking again may bring them.
    pub unread: usize,
}

/// What was heard from `from` up to `to`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LookBack {
    pub from: i64,
    pub to: i64,
    /// Most played first; one the server no longer has is left out.
    pub songs: Vec<HeardSong>,
    /// Longest heard first.
    pub artists: Vec<HeardArtist>,
    /// Longest heard first; one the server no longer has is left out.
    pub albums: Vec<HeardAlbum>,
    /// One per hour with any listening, oldest first.
    pub hours: Vec<HeardHour>,
    /// The oldest time in the whole log, the server's plays included.
    pub first: Option<i64>,
    pub by: HeardBy,
    /// Plays left out because their songs did not come: asking again may bring them.
    pub unread: usize,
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

#[derive(Debug, Clone, PartialEq)]
pub struct HeardAlbum {
    pub album: Album,
    /// Songs of it heard.
    pub plays: u32,
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardHour {
    /// When the hour began.
    pub at: i64,
    pub seconds: f64,
}

/// Plays and seconds of one song, artist or album.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ranked {
    /// The song's or album's id, or the artist's name.
    key: String,
    /// The album to ask for it: the one it was heard on last.
    album_id: String,
    plays: u32,
    seconds: f64,
}

/// klang's `log` with the server's plays it lacks (`plays`) added, each as long as its song.
/// One whose song is not in `songs` (the server no longer has it) is left out.
pub(crate) fn merged(
    mut log: Vec<Listen>,
    plays: &[&Scrobbled],
    songs: &HashMap<String, Song>,
) -> Vec<Listen> {
    log.extend(plays.iter().filter_map(|play| {
        let song = songs.get(&play.song_id)?;
        Some(Listen {
            year: history::year_of(play.at),
            album_id: song.album_id.clone(),
            seconds: f64::from(song.duration_s),
            song_id: Some(song.id.clone()),
            artist: Some(song.artist.clone()),
            at: Some(play.at),
            radio: false,
        })
    }));
    log
}

/// The log's side of a `LookBack`: ids only, all of them, best first.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    from: i64,
    to: i64,
    songs: Vec<Ranked>,
    artists: Vec<Ranked>,
    albums: Vec<Ranked>,
    hours: Vec<HeardHour>,
    first: Option<i64>,
    before: Option<f64>,
}

/// `older` is the oldest play there is, where `log` does not hold all.
pub(crate) fn tally(log: &[Listen], from: i64, to: i64, older: Option<i64>) -> Tally {
    let timed = || log.iter().filter_map(|l| Some((l.at?, l)));
    let first = timed().map(|(at, _)| at).chain(older).min();

    let mut songs: HashMap<&str, Ranked> = HashMap::new();
    let mut artists: HashMap<&str, Ranked> = HashMap::new();
    let mut albums: HashMap<&str, Ranked> = HashMap::new();
    let mut hours: HashMap<i64, f64> = HashMap::new();
    for (at, listen) in timed().filter(|(at, _)| (from..to).contains(at)) {
        *hours.entry(at - at.rem_euclid(HOUR_S)).or_default() += listen.seconds;
        count(&mut albums, &listen.album_id, listen);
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
        albums: ranked(albums, |a, b| b.seconds.total_cmp(&a.seconds)),
        hours,
        first,
        before: before(log, from, to, first),
    }
}

fn count<'a>(into: &mut HashMap<&'a str, Ranked>, key: &'a str, listen: &Listen) {
    let entry = into.entry(key).or_insert_with(|| Ranked {
        key: key.to_string(),
        album_id: String::new(),
        plays: 0,
        seconds: 0.0,
    });
    entry.album_id.clone_from(&listen.album_id);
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

/// Where the span as long as `from..to` just before it begins.
pub(crate) fn span_before(from: i64, to: i64) -> i64 {
    from.saturating_sub(to.saturating_sub(from))
}

/// Seconds of that span.
fn before(log: &[Listen], from: i64, to: i64, first: Option<i64>) -> Option<f64> {
    let start = span_before(from, to);
    if from <= 0 || first? > start {
        return None;
    }
    let span = log
        .iter()
        .filter(|l| l.at.is_some_and(|at| (start..from).contains(&at)));
    Some(span.map(|l| l.seconds).sum())
}

/// What the server says of the albums asked so far; `None`: gone.
struct Shelf<F> {
    fetch: F,
    asked: HashMap<String, Option<(Album, Vec<Song>)>>,
}

impl<F: Fn(&str) -> Result<(Album, Vec<Song>), Error>> Shelf<F> {
    /// The album with its songs, asked for once.
    fn get(&mut self, id: &str) -> Result<Option<&(Album, Vec<Song>)>, Error> {
        let kept = match self.asked.entry(id.to_string()) {
            Entry::Occupied(kept) => kept.into_mut(),
            Entry::Vacant(free) => free.insert(match (self.fetch)(id) {
                Ok(found) => Some(found),
                Err(Error::NotFound) => None,
                Err(why) => return Err(why),
            }),
        };
        Ok(kept.as_ref())
    }
}

/// `tally` with names: the `named` best songs, artists and albums. Each album is asked of
/// `fetch` once. A gone album or song is left out; any other failure is the whole load's.
/// With 0 nothing is asked: only the first artist comes, by the name in the log, without id.
pub(crate) fn resolve(
    tally: Tally,
    named: usize,
    fetch: impl Fn(&str) -> Result<(Album, Vec<Song>), Error>,
) -> Result<LookBack, Error> {
    let named = named.min(MOST_NAMED);
    let mut shelf = Shelf {
        fetch,
        asked: HashMap::new(),
    };
    Ok(LookBack {
        from: tally.from,
        to: tally.to,
        songs: songs(&tally.songs, named, &mut shelf)?,
        artists: artists(&tally.artists, named, &mut shelf)?,
        albums: albums(&tally.albums, named, &mut shelf)?,
        hours: tally.hours,
        first: tally.first,
        // The caller's to say: a tally does not know whose plays it counted.
        by: HeardBy::default(),
        unread: 0,
        song_count: tally.songs.len(),
        before: tally.before,
    })
}

/// `resolve` for each of `tallies`, with the `named` longest heard albums only: what "On
/// this day" shows. Each album is asked once; one that cannot be had is passed over. An error
/// only where one failed and nothing at all came, or `MOST_FAILED` failed in a row.
pub(crate) fn resolve_albums(
    tallies: Vec<Tally>,
    named: usize,
    fetch: impl Fn(&str) -> Result<(Album, Vec<Song>), Error>,
) -> Result<Vec<LookBack>, Error> {
    let named = named.min(MOST_NAMED);
    let mut asked: HashMap<String, Option<Album>> = HashMap::new();
    let mut failed = None;
    let mut in_row = 0;
    let mut ask = |id: &str| {
        let found = match fetch(id) {
            Ok((album, _)) => Some(album),
            Err(Error::NotFound) => None,
            Err(why) => {
                in_row += 1;
                if in_row == MOST_FAILED {
                    return Err(why);
                }
                failed = Some(why);
                return Ok(None);
            }
        };
        in_row = 0;
        Ok(found)
    };

    let mut days = Vec::new();
    for tally in tallies {
        let mut albums = Vec::new();
        for one in tally.albums.iter().take(named * TRIES) {
            if albums.len() == named {
                break;
            }
            let found = match asked.entry(one.key.clone()) {
                Entry::Occupied(known) => known.get().clone(),
                Entry::Vacant(new) => new.insert(ask(&one.key)?).clone(),
            };
            albums.extend(found.map(|album| HeardAlbum {
                album,
                plays: one.plays,
                seconds: one.seconds,
            }));
        }
        days.push(LookBack {
            from: tally.from,
            to: tally.to,
            albums,
            ..LookBack::default()
        });
    }

    match failed {
        Some(why) if days.iter().all(|day| day.albums.is_empty()) => Err(why),
        _ => Ok(days),
    }
}

fn songs<F>(ranked: &[Ranked], named: usize, shelf: &mut Shelf<F>) -> Result<Vec<HeardSong>, Error>
where
    F: Fn(&str) -> Result<(Album, Vec<Song>), Error>,
{
    let mut out = Vec::new();
    for one in ranked.iter().take(named * TRIES) {
        if out.len() == named {
            break;
        }
        let found = shelf.get(&one.album_id)?;
        let song = found.and_then(|(_, tracks)| tracks.iter().find(|song| song.id == one.key));
        out.extend(song.map(|song| HeardSong {
            song: song.clone(),
            plays: one.plays,
            seconds: one.seconds,
        }));
    }
    Ok(out)
}

fn artists<F>(
    ranked: &[Ranked],
    named: usize,
    shelf: &mut Shelf<F>,
) -> Result<Vec<HeardArtist>, Error>
where
    F: Fn(&str) -> Result<(Album, Vec<Song>), Error>,
{
    let mut out = Vec::new();
    for one in ranked.iter().take(named.max(1)) {
        let found = if named > 0 {
            shelf.get(&one.album_id)?
        } else {
            None
        };
        out.push(HeardArtist {
            id: found.map_or_else(String::new, |(_, tracks)| artist_id(tracks, &one.key)),
            name: one.key.clone(),
            plays: one.plays,
            seconds: one.seconds,
        });
    }
    Ok(out)
}

fn albums<F>(
    ranked: &[Ranked],
    named: usize,
    shelf: &mut Shelf<F>,
) -> Result<Vec<HeardAlbum>, Error>
where
    F: Fn(&str) -> Result<(Album, Vec<Song>), Error>,
{
    let mut out = Vec::new();
    for one in ranked.iter().take(named * TRIES) {
        if out.len() == named {
            break;
        }
        out.extend(shelf.get(&one.key)?.map(|(album, _)| HeardAlbum {
            album: album.clone(),
            plays: one.plays,
            seconds: one.seconds,
        }));
    }
    Ok(out)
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
