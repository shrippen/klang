//! "Looking back" and the hours per year and album with the server's plays: which are asked
//! for, what of them is kept while klang runs, and klang's log where the server does not tell.
//!
//! ```text
//!  kept:     ├── older span ──┤├──── first span asked, open to now ────▶
//!  again:    of each part only what the server counted since (rows come by id)
//!  further:  only the part before the oldest kept
//! ```

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use klang_navidrome::{Album, Error as Nd, Scrobbled, Song};

use super::diary::{CLOSED, Counted, UNKNOWN, at_once, counted, fetch_songs};
use super::{Error, Library};
use crate::diary::{NoHistory, SAME_PLAY_S, unlogged};
use crate::history::{self, Heard, Listen, YearShare};
use crate::lookback::{self, HeardBy, History, LookBack};
use crate::source::Source;

/// The upper end of a part that is open: the year 9999.
const OPEN: i64 = 253_402_300_799;
/// Longest a play may have run past a span's end and still be in klang's log as begun in it.
const LONGEST_PLAY_S: i64 = 3600;
/// Nobody waits for the load any more.
const GIVEN_UP: &str = "given up";

/// The server's plays from `from` to `to`, as far as it had counted them, in its order.
#[derive(Clone)]
struct Part {
    from: i64,
    to: i64,
    rows: Vec<Scrobbled>,
}

/// What was asked of the server while klang runs. Each lock is held to read or to write,
/// never while the server is asked: one load does not wait for another's answer.
#[derive(Default)]
pub(super) struct Kept {
    parts: Mutex<Vec<Part>>,
    /// Songs of those plays the list of names did not have.
    songs: Mutex<HashMap<String, Song>>,
}

fn lock<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

type Albums = HashMap<String, Result<(Album, Vec<Song>), Error>>;

/// Whether anybody still waits for the answer.
type Wanted<'a> = &'a (dyn Fn() -> bool + Sync);

/// klang's log with what the server counted beside it, and whose plays that makes.
struct Gathered {
    log: Vec<Listen>,
    by: HeardBy,
    /// The oldest play the server has.
    oldest: Option<i64>,
    /// When the plays were that are left out because their songs did not come.
    lacking: Vec<i64>,
}

impl Gathered {
    /// klang's log alone.
    fn own(log: Vec<Listen>, by: HeardBy) -> Gathered {
        Gathered {
            log,
            by,
            oldest: None,
            lacking: Vec::new(),
        }
    }
}

impl Library {
    /// What was heard from `from` up to `to` (Unix seconds), with the `named` best
    /// songs, artists and albums. Blocking: the server's plays it has not told yet, their
    /// songs, one request per album named (0 asks none); once `wanted` says no, no further.
    pub fn look_back(
        &self,
        from: i64,
        to: i64,
        named: usize,
        wanted: Wanted,
    ) -> Result<LookBack, String> {
        let log = self.listens()?;
        let before = lookback::span_before(from, to);
        let heard = self.with_plays(log, |source, _, oldest| {
            // The span before is only compared with where the server counted it all.
            let compared = from > 0 && oldest <= before;
            let needed = if compared { before } else { from };
            self.kept_plays(source, (needed - SAME_PLAY_S).max(0), wanted)
        });
        let heard = self.add_plays(heard, wanted);

        let tally = lookback::tally(&heard.log, from, to, heard.oldest);
        let back = lookback::resolve(tally, named, |id| self.album(id));
        let back = back.map_err(|why| why.to_string())?;

        // Else every program's plays would be held against klang's alone, or against a
        // span some songs are missing of.
        let lately = heard.oldest.is_some_and(|oldest| oldest > before);
        let short = heard.lacking.iter().any(|at| (before..from).contains(at));
        let unread = heard.lacking.iter().filter(|at| (from..to).contains(*at));

        Ok(LookBack {
            by: heard.by,
            unread: unread.count(),
            before: back.before.filter(|_| !lately && !short),
            ..back
        })
    }

    /// For "On this day": the `named` longest heard albums of each of `spans` (`from`, `to`),
    /// no songs or artists. A span without one is left out. Each span is asked for by itself:
    /// they lie years apart. With them whether asking again later may bring more.
    pub fn on_days(
        &self,
        spans: &[(i64, i64)],
        named: usize,
        wanted: Wanted,
    ) -> Result<(Vec<LookBack>, bool), String> {
        let log = self.listens()?;
        let heard = self.with_plays(log, |source, _, oldest| {
            let mut plays = Vec::new();
            for &(from, to) in spans.iter().filter(|span| span.1 > oldest) {
                if !wanted() {
                    break;
                }
                let from = from.saturating_sub(SAME_PLAY_S);
                plays.extend(source.scrobbled(from, to.saturating_add(LONGEST_PLAY_S))?);
            }
            Ok(plays)
        });
        let heard = self.add_plays(heard, wanted);

        let tallies = spans.iter();
        let tallies = tallies.map(|&(from, to)| lookback::tally(&heard.log, from, to, None));
        let days = lookback::resolve_albums(tallies.collect(), named, |id| self.album(id))
            .map_err(|why| why.to_string())?;

        let days = days
            .into_iter()
            .filter(|day| !day.albums.is_empty())
            .collect();
        let may_grow = !heard.lacking.is_empty() || may_change(heard.by);

        Ok((days, may_grow))
    }

    /// Hours heard per year and album: the server's plays and klang's log, or the demo's
    /// past. A time counts in its year of `years` (`history::dated`). Once `wanted` says no,
    /// no further.
    pub fn history(
        &self,
        years: &[(i64, i64)],
        wanted: Wanted,
    ) -> Result<History<YearShare>, String> {
        let made = self.source().ok().and_then(|source| source.made_history());
        if let Some(rows) = made {
            return Ok(History {
                rows,
                by: HeardBy::Navidrome,
                unread: 0,
            });
        }

        let log = history::read(&self.history)?;
        let own = log.len();
        let heard = self.with_plays(log, |source, _, _| self.kept_plays(source, 0, wanted));
        let heard = self.add_plays(heard, wanted);
        let (by, unread) = (heard.by, heard.lacking.len());
        let mut log = heard.log;
        history::dated(&mut log, years);
        let server = log.split_off(own);
        let new = history::untaken(&log, server);
        log.extend(new);

        Ok(History {
            rows: history::shares(&log),
            by,
            unread,
        })
    }

    /// The history with each album and its songs, best first, for the modes: of a year only
    /// the albums they can show (`history::bounded`). Blocking: the server's plays it has
    /// not told yet, one request per album named; once `wanted` says no, it fails.
    pub fn heard(&self, years: &[(i64, i64)], wanted: Wanted) -> Result<History<Heard>, String> {
        let history = self.history(years, wanted)?;
        let shares = history::bounded(history.rows);
        let (albums, lost) = self.albums_of(&shares, wanted);
        if !wanted() {
            return Err(GIVEN_UP.into());
        }
        // Without an answer only after a failure, and after `at_once` gave up.
        let lost = lost.unwrap_or_else(|| Error::Navidrome(GIVEN_UP.into()));

        let rows = history::heard(shares, |id| {
            albums.get(id).cloned().unwrap_or_else(|| Err(lost.clone()))
        });
        Ok(History {
            rows,
            by: history.by,
            unread: history.unread,
        })
    }

    /// The albums of `shares`, several asked at once; those without an answer are left out,
    /// with why one failed.
    fn albums_of(&self, shares: &[YearShare], wanted: Wanted) -> (Albums, Option<Error>) {
        let ids: BTreeSet<&str> = shares
            .iter()
            .map(|share| share.album_id.as_str())
            .filter(|id| !id.is_empty())
            .collect();
        let (found, lost) = at_once(ids.into_iter().collect(), wanted, |id: &str| {
            match self.album(id) {
                Err(Error::NotFound) => Ok((id.to_string(), Err(Error::NotFound))),
                other => other.map(|album| (id.to_string(), Ok(album))),
            }
        });

        (found.into_iter().collect(), lost)
    }

    /// The plays `ask` gets from a server that tells them, given its oldest; else why klang's
    /// log stands alone. The demo's past is its own.
    fn with_plays(
        &self,
        log: Vec<Listen>,
        ask: impl FnOnce(&dyn Source, &[Listen], i64) -> Result<Vec<Scrobbled>, Error>,
    ) -> (Gathered, Vec<Scrobbled>) {
        let alone = |log, by| (Gathered::own(log, by), Vec::new());
        let Ok(source) = self.source() else {
            return alone(log, HeardBy::Unread);
        };
        if source.made_past().is_some() {
            return alone(log, HeardBy::Navidrome);
        }

        let oldest = match counted(source, || source.oldest_play()) {
            Ok(Counted::Told(Some(oldest))) => oldest,
            Ok(Counted::Told(None)) => return alone(log, HeardBy::Empty),
            Ok(Counted::Missing(NoHistory::TooOld)) => return alone(log, HeardBy::TooOld),
            Ok(Counted::Missing(NoHistory::Plain(_))) => return alone(log, HeardBy::Plain),
            Err(why) => {
                log::warn!("looking back: {why}");
                return alone(log, why_not(&why));
            }
        };
        match ask(source, &log, oldest) {
            Ok(plays) => {
                let heard = Gathered {
                    log,
                    by: HeardBy::Navidrome,
                    oldest: Some(oldest),
                    lacking: Vec::new(),
                };
                (heard, plays)
            }
            Err(why) => {
                log::warn!("looking back: {why}");
                alone(log, why_not(&why))
            }
        }
    }

    /// The log with those of `plays` it lacks. Without their songs the log stands alone.
    fn add_plays(
        &self,
        (mut heard, plays): (Gathered, Vec<Scrobbled>),
        wanted: Wanted,
    ) -> Gathered {
        let new = unlogged(&plays, &heard.log);
        if new.is_empty() {
            return heard;
        }
        let Ok(source) = self.source() else {
            return heard;
        };
        // Sorted: the same plays are asked in the same bundles.
        let ids: BTreeSet<&str> = new.iter().map(|play| play.song_id.as_str()).collect();
        let ids: Vec<&str> = ids.into_iter().collect();
        let mut songs = self.names.songs(&ids);
        {
            let kept = lock(&self.kept.songs);
            let known = ids.iter().filter_map(|id| kept.get_key_value(*id));
            songs.extend(known.map(|(id, song)| (id.clone(), song.clone())));
        }
        let lacked: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|id| !songs.contains_key(*id))
            .collect();
        let short = match fetch_songs(source, &ids, &mut songs, wanted) {
            Ok(short) => short,
            Err(why) => {
                log::warn!("looking back: {why}");
                return Gathered::own(heard.log, why_not(&why));
            }
        };
        {
            let came = lacked.iter().filter_map(|id| songs.get_key_value(*id));
            let came = came.map(|(id, song)| (id.clone(), song.clone()));
            lock(&self.kept.songs).extend(came);
        }
        // Not come is not gone: what was not answered is missing, and asked again next time.
        let missing = |play: &&&Scrobbled| {
            !songs.contains_key(&play.song_id) && !short.answered.contains(&play.song_id)
        };
        heard.lacking = new.iter().filter(missing).map(|play| play.at).collect();
        heard.log = lookback::merged(heard.log, &new, &songs);
        heard
    }

    /// The server's plays from `from` on: what is kept, and what is new or further back
    /// than that. A given up asking keeps nothing of what it began.
    fn kept_plays(
        &self,
        source: &dyn Source,
        from: i64,
        wanted: Wanted,
    ) -> Result<Vec<Scrobbled>, Error> {
        let mut parts = lock(&self.kept.parts).clone();
        for part in &mut parts {
            part.renew(source, wanted)?;
        }
        let covered = parts.iter().map(|part| part.from).min();
        if covered.is_none_or(|covered| from < covered) {
            let to = covered.map_or(OPEN, |covered| covered - 1);
            let rows = source.scrobbled_since(from, to, 0, wanted)?;
            if wanted() {
                parts.push(Part { from, to, rows });
            }
        }

        let rows = parts.iter().flat_map(|part| &part.rows);
        let plays = rows.filter(|play| play.at >= from).cloned().collect();
        if wanted() {
            *lock(&self.kept.parts) = parts;
        }
        Ok(plays)
    }
}

/// Why the server's list was not read, as far as the page tells it apart.
fn why_not(error: &Error) -> HeardBy {
    let Error::Navidrome(why) = error else {
        return HeardBy::Unread;
    };
    let said = |nd: Nd| *why == nd.to_string();

    if said(Nd::TimedOut) || said(Nd::Unreachable) {
        return HeardBy::Away;
    }
    if said(Nd::Auth) {
        return HeardBy::Refused;
    }
    if said(Nd::NoLogin) || why == CLOSED || why == UNKNOWN {
        return HeardBy::Closed;
    }
    HeardBy::Unread
}

/// Whether the reason may be gone the next time: a server's trouble, or a yes to http.
fn may_change(by: HeardBy) -> bool {
    !matches!(by, HeardBy::Navidrome | HeardBy::TooOld | HeardBy::Empty)
}

impl Part {
    /// Takes in what the server counted since. The last row kept is asked again: where it
    /// is not there any more, plays were deleted and the part is read anew.
    fn renew(&mut self, source: &dyn Source, wanted: Wanted) -> Result<(), Error> {
        if !wanted() {
            return Ok(());
        }
        let start = self.rows.len().saturating_sub(1);
        let mut new = source.scrobbled_since(self.from, self.to, start, wanted)?;
        let moved = self
            .rows
            .last()
            .is_some_and(|last| new.first() != Some(last));
        if moved {
            new = source.scrobbled_since(self.from, self.to, 0, wanted)?;
        }
        if !wanted() {
            return Ok(());
        }

        if moved {
            self.rows.clear();
        }
        let known = usize::from(!moved && !self.rows.is_empty());
        self.rows.extend(new.into_iter().skip(known));
        Ok(())
    }
}
