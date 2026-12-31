//! "Looking back" with the server's plays: which are asked for, what of them is kept while
//! klang runs, and klang's log where the server does not tell.
//!
//! ```text
//!  kept:     ├── older span ──┤├──── first span asked, open to now ────▶
//!  again:    of each part only what the server counted since (rows come by id)
//!  further:  only the part before the oldest kept
//! ```

use std::collections::{BTreeSet, HashMap};
use std::sync::PoisonError;

use klang_navidrome::{Scrobbled, Song};

use super::Library;
use super::diary::{Counted, counted, fetch_songs};
use crate::diary::{NoHistory, SAME_PLAY_S, unlogged};
use crate::history::Listen;
use crate::lookback::{self, HeardBy, LookBack};
use crate::source::Source;

/// The upper end of a part that is open: the year 9999.
const OPEN: i64 = 253_402_300_799;
/// Longest a play may have run past a span's end and still be in klang's log as begun in it.
const LONGEST_PLAY_S: i64 = 3600;

/// The server's plays from `from` to `to`, as far as it had counted them, in its order.
struct Part {
    from: i64,
    to: i64,
    rows: Vec<Scrobbled>,
}

/// What was asked of the server while klang runs.
#[derive(Default)]
pub(super) struct Kept {
    parts: Vec<Part>,
    /// Songs of those plays the list of names did not have.
    songs: HashMap<String, Song>,
}

/// Whether anybody still waits for the answer.
type Wanted<'a> = &'a (dyn Fn() -> bool + Sync);

/// klang's log with what the server counted beside it, and whose plays that makes.
struct Gathered {
    log: Vec<Listen>,
    by: HeardBy,
    /// The oldest play the server has.
    oldest: Option<i64>,
}

impl Gathered {
    /// klang's log alone.
    fn own(log: Vec<Listen>, by: HeardBy) -> Gathered {
        Gathered {
            log,
            by,
            oldest: None,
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
        let heard = self.with_plays(log, |source, log, oldest| {
            let first = log.iter().filter_map(|l| l.at).chain([oldest]).min();
            // The span before is only compared with where something older is known.
            let before = lookback::span_before(from, to);
            let compared = from > 0 && first.is_some_and(|first| first <= before);
            let needed = if compared { before } else { from };
            self.kept_plays(source, (needed - SAME_PLAY_S).max(0), wanted)
        });
        let heard = self.add_plays(heard, wanted);

        let tally = lookback::tally(&heard.log, from, to, heard.oldest);
        let back = lookback::resolve(tally, named, |id| self.album(id));
        let back = back.map_err(|why| why.to_string())?;

        Ok(LookBack {
            by: heard.by,
            ..back
        })
    }

    /// For "On this day": the `named` longest heard albums of each of `spans` (`from`, `to`),
    /// no songs or artists. A span without one is left out. Each span is asked for by itself:
    /// they lie years apart.
    pub fn on_days(
        &self,
        spans: &[(i64, i64)],
        named: usize,
        wanted: Wanted,
    ) -> Result<Vec<LookBack>, String> {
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

        Ok(days
            .into_iter()
            .filter(|day| !day.albums.is_empty())
            .collect())
    }

    /// The plays `ask` gets from a server that tells them, given its oldest; else why klang's
    /// log stands alone. The demo's past is its own.
    fn with_plays(
        &self,
        log: Vec<Listen>,
        ask: impl FnOnce(&dyn Source, &[Listen], i64) -> Result<Vec<Scrobbled>, super::Error>,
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
                return alone(log, HeardBy::Unread);
            }
        };
        match ask(source, &log, oldest) {
            Ok(plays) => {
                let heard = Gathered {
                    log,
                    by: HeardBy::Navidrome,
                    oldest: Some(oldest),
                };
                (heard, plays)
            }
            Err(why) => {
                log::warn!("looking back: {why}");
                alone(log, HeardBy::Unread)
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
            let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let known = ids.iter().filter_map(|id| kept.songs.get_key_value(*id));
            songs.extend(known.map(|(id, song)| (id.clone(), song.clone())));
        }
        let lacked: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|id| !songs.contains_key(*id))
            .collect();
        if let Err(why) = fetch_songs(source, &ids, &mut songs, wanted) {
            log::warn!("looking back: {why}");
            return Gathered::own(heard.log, HeardBy::Unread);
        }
        {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let came = lacked.iter().filter_map(|id| songs.get_key_value(*id));
            kept.songs
                .extend(came.map(|(id, song)| (id.clone(), song.clone())));
        }
        heard.log = lookback::merged(heard.log, &new, &songs);
        heard
    }

    /// The server's plays from `from` on: what is kept, and what is new or further back
    /// than that. One asking at a time; a given up one keeps nothing of what it began.
    fn kept_plays(
        &self,
        source: &dyn Source,
        from: i64,
        wanted: Wanted,
    ) -> Result<Vec<Scrobbled>, super::Error> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        for part in &mut kept.parts {
            part.renew(source, wanted)?;
        }
        let covered = kept.parts.iter().map(|part| part.from).min();
        if covered.is_none_or(|covered| from < covered) {
            let to = covered.map_or(OPEN, |covered| covered - 1);
            let rows = source.scrobbled_since(from, to, 0, wanted)?;
            if wanted() {
                kept.parts.push(Part { from, to, rows });
            }
        }

        let rows = kept.parts.iter().flat_map(|part| &part.rows);
        Ok(rows.filter(|play| play.at >= from).cloned().collect())
    }
}

impl Part {
    /// Takes in what the server counted since. The last row kept is asked again: where it
    /// is not there any more, plays were deleted and the part is read anew.
    fn renew(&mut self, source: &dyn Source, wanted: Wanted) -> Result<(), super::Error> {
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
