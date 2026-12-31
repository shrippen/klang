//! The history day by day, as the library puts it together: the plays the server counted, their
//! songs, and from klang's log which of them a radio chose.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use klang_navidrome::{Scrobbled, Song};

use super::{Error, Library};
use crate::diary::{self, Diary, NoHistory};
use crate::history;
use crate::source::Source;

/// Songs asked in one request: the ids stay within a few KB of address.
const BUNDLE: usize = 100;
/// Requests at the server at once.
const AT_ONCE: usize = 8;
/// Asks failing in a row after which the server counts as gone: each may take until the
/// time limit.
const MOST_FAILED: usize = 3;

/// What the server says it counted, or why it cannot be asked.
enum Counted {
    Plays(Vec<Scrobbled>),
    Missing(NoHistory),
}

impl Library {
    /// What was heard on the days `spans` (`(from, to)` in Unix seconds, newest first).
    /// Blocking: one request per `BUNDLE` songs; once `wanted` says no, no further.
    pub fn diary(
        &self,
        spans: &[(i64, i64)],
        wanted: &(dyn Fn() -> bool + Sync),
    ) -> Result<Diary, String> {
        let source = self.source().map_err(|why| why.to_string())?;
        let from = spans.iter().map(|span| span.0).min().unwrap_or(0);
        let to = spans.iter().map(|span| span.1).max().unwrap_or(0);

        let server = match counted(source, from, to).map_err(|why| why.to_string())? {
            Counted::Plays(plays) => plays,
            Counted::Missing(why) => {
                return Ok(Diary {
                    missing: Some(why),
                    ..Diary::default()
                });
            }
        };
        let ids: HashSet<&str> = server.iter().map(|play| play.song_id.as_str()).collect();
        let ids: Vec<&str> = ids.into_iter().collect();
        // What the list of names already holds is not asked again.
        let mut songs = self.names.songs(&ids);
        fetch_songs(source, &ids, &mut songs, wanted).map_err(|why| why.to_string())?;
        // Only for the label: a log that does not read costs that and nothing else.
        let log = match source.made_diary() {
            Some(log) => log,
            None => history::read(&self.history).unwrap_or_else(|why| {
                log::warn!("history: {why}");
                Vec::new()
            }),
        };

        Ok(Diary {
            days: diary::days(&server, &log, &songs, spans),
            missing: None,
        })
    }
}

fn counted(source: &dyn Source, from: i64, to: i64) -> Result<Counted, Error> {
    if let Some(address) = source.login_needs_yes()? {
        return Ok(Counted::Missing(NoHistory::Plain(address)));
    }
    match source.scrobbled(from, to) {
        Ok(plays) => Ok(Counted::Plays(plays)),
        Err(Error::NotFound) => Ok(Counted::Missing(NoHistory::TooOld)),
        Err(why) => Err(why),
    }
}

/// Gives `songs` those of `ids` it lacks, `BUNDLE` in one ask. Whatever came stays; a
/// failure is told only if there is no song at all.
fn fetch_songs(
    source: &dyn Source,
    ids: &[&str],
    songs: &mut HashMap<String, Song>,
    wanted: &(dyn Fn() -> bool + Sync),
) -> Result<(), Error> {
    let lacking: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !songs.contains_key(*id))
        .collect();
    let bundles = lacking.chunks(BUNDLE).collect();
    let (found, lost) = at_once(bundles, wanted, |ids| source.songs_by_id(ids));
    let found = found.into_iter().flatten();
    songs.extend(found.map(|song| (song.id.clone(), song)));

    match lost {
        Some(why) if songs.is_empty() => Err(why),
        _ => Ok(()),
    }
}

/// What `fetch` gives for each of `asks`, up to `AT_ONCE` at a time, and a failure passed
/// over: what fails is left out. After `MOST_FAILED` in a row nothing more is asked. What
/// is gone is no failure.
fn at_once<A: Copy + Send + Sync, T: Send>(
    asks: Vec<A>,
    wanted: &(dyn Fn() -> bool + Sync),
    fetch: impl Fn(A) -> Result<T, Error> + Sync,
) -> (Vec<T>, Option<Error>) {
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let given_up = AtomicBool::new(false);
    let work = || {
        let mut found = Vec::new();
        let mut error = None;
        while wanted() && !given_up.load(Ordering::Relaxed) {
            let Some(ask) = asks.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            match fetch(*ask) {
                Ok(one) => found.push(one),
                Err(Error::NotFound) => {}
                Err(why) => {
                    error = Some(why);
                    if failed.fetch_add(1, Ordering::Relaxed) + 1 >= MOST_FAILED {
                        given_up.store(true, Ordering::Relaxed);
                    }
                    continue;
                }
            }
            failed.store(0, Ordering::Relaxed);
        }
        (found, error)
    };

    let parts: Vec<(Vec<T>, Option<Error>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..AT_ONCE.min(asks.len()))
            .map(|_| scope.spawn(work))
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().expect("a fetching thread does not panic"))
            .collect()
    });
    let mut found = Vec::new();
    let mut error = None;
    for (part, why) in parts {
        found.extend(part);
        error = error.or(why);
    }

    (found, error)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn away() -> Error {
        Error::Navidrome("away".into())
    }

    #[test]
    fn a_gone_song_is_left_out_and_one_failure_passed_over() {
        let found = at_once(vec!["a", "gone", "bad", "b"], &|| true, |id| match id {
            "gone" => Err(Error::NotFound),
            "bad" => Err(away()),
            _ => Ok(id.to_string()),
        });
        let (mut found, passed) = found;
        assert_eq!(passed, Some(away()));
        found.sort();
        assert_eq!(found, ["a", "b"]);
    }

    /// A server that stopped answering is not asked for every song of 90 days.
    #[test]
    fn a_dead_server_is_given_up() {
        let asked = AtomicUsize::new(0);
        let ids = vec!["x"; 200];
        let found: (Vec<()>, Option<Error>) = at_once(ids, &|| true, |_| {
            asked.fetch_add(1, Ordering::Relaxed);
            Err(away())
        });
        assert_eq!(found, (vec![], Some(away())));
        assert!(asked.into_inner() <= MOST_FAILED + AT_ONCE);
    }
}
