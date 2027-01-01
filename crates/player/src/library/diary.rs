//! The history day by day, as the library puts it together: the plays the server counted, their
//! songs, and from klang's log which of them a radio chose.

use klang_navidrome::SignInFor;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use klang_navidrome::Song;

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
/// The first Navidrome that tells its plays.
const FIRST_TELLING: (u32, u32) = (0, 64);
pub(super) const CLOSED: &str = "the way /api is closed, perhaps by a proxy in front of the server";
pub(super) const UNKNOWN: &str = "the history is not there: the server is older than 0.64, or the way /api is closed, perhaps by a proxy";

/// What the server says of its plays, or why it cannot be asked.
pub(super) enum Counted<T> {
    Told(T),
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

        let asked = counted(source, || source.scrobbled(from, to));
        let server = match asked.map_err(|why| why.to_string())? {
            Counted::Told(plays) => plays,
            Counted::Missing(why) => {
                return Ok(Diary {
                    missing: Some(why),
                    ..Diary::default()
                });
            }
        };
        // Sorted: the same plays are asked in the same bundles.
        let ids: BTreeSet<&str> = server.iter().map(|play| play.song_id.as_str()).collect();
        let ids: Vec<&str> = ids.into_iter().collect();
        // What the list of names already holds is not asked again.
        let mut songs = self.names.songs(&ids);
        let short = fetch_songs(source, &ids, &mut songs, wanted).map_err(|why| why.to_string())?;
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
            unread: short.unread,
            gone: short.gone,
        })
    }
}

/// `ask`s the server for plays; where it does not tell them, why.
pub(super) fn counted<T>(
    source: &dyn Source,
    ask: impl FnOnce() -> Result<T, Error>,
) -> Result<Counted<T>, Error> {
    if let Some(address) = source.login_needs_yes(SignInFor::Plays)? {
        return Ok(Counted::Missing(NoHistory::Plain(address)));
    }
    match ask() {
        Ok(told) => Ok(Counted::Told(told)),
        // Signed in and no such address: an old server, or a way closed before it.
        Err(Error::NotFound) => match source.server_version()?.as_deref().and_then(release) {
            Some(release) if release < FIRST_TELLING => Ok(Counted::Missing(NoHistory::TooOld)),
            Some(_) => Err(Error::Navidrome(CLOSED.into())),
            None => Err(Error::Navidrome(UNKNOWN.into())),
        },
        Err(why) => Err(why),
    }
}

/// Major and minor of `version` ("0.63.2 (abc)"); none for a build of one's own ("dev").
fn release(version: &str) -> Option<(u32, u32)> {
    let mut parts = version
        .split(['.', ' ', '-'])
        .map(|part| part.parse::<u32>().ok());

    parts.next().flatten().zip(parts.next().flatten())
}

/// The songs a list lacks.
#[derive(Default)]
pub(super) struct Short {
    /// Not come: asking failed, or was given up.
    pub(super) unread: usize,
    /// The server answered without them.
    pub(super) gone: usize,
    /// Those asked about and answered, with a song or without.
    pub(super) answered: HashSet<String>,
}

/// Gives `songs` those of `ids` it lacks, `BUNDLE` in one ask, and counts what is still
/// lacking. Whatever came stays; a failure fails the load only if there is no song at all.
pub(super) fn fetch_songs(
    source: &dyn Source,
    ids: &[&str],
    songs: &mut HashMap<String, Song>,
    wanted: &(dyn Fn() -> bool + Sync),
) -> Result<Short, Error> {
    let lacking: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !songs.contains_key(*id))
        .collect();
    let bundles = lacking.chunks(BUNDLE).collect();
    let (found, lost) = at_once(bundles, wanted, |ids: &[&str]| {
        Ok((ids.to_vec(), source.songs_by_id(ids)?))
    });
    let mut answered = HashSet::new();
    let mut came = 0;
    for (asked, found) in found {
        answered.extend(asked.into_iter().map(str::to_string));
        came += found.len();
        songs.extend(found.into_iter().map(|song| (song.id.clone(), song)));
    }
    let short = Short {
        unread: lacking.len() - answered.len(),
        gone: answered.len().saturating_sub(came),
        answered,
    };

    let Some(why) = lost else {
        return Ok(short);
    };
    if songs.is_empty() {
        return Err(match why {
            Error::NotFound => Error::Navidrome(CLOSED.into()),
            other => other,
        });
    }
    log::warn!("history: {} songs did not come: {why}", short.unread);
    Ok(short)
}

/// What `fetch` gives for each of `asks`, up to `AT_ONCE` at a time, and a failure passed
/// over: what fails is left out. After `MOST_FAILED` in a row nothing more is asked.
pub(super) fn at_once<A: Copy + Send + Sync, T: Send>(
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
    fn one_failure_is_passed_over() {
        let found = at_once(vec!["a", "bad", "b"], &|| true, |id| match id {
            "bad" => Err(away()),
            _ => Ok(id.to_string()),
        });
        let (mut found, passed) = found;
        assert_eq!(passed, Some(away()));
        found.sort();
        assert_eq!(found, ["a", "b"]);
    }

    #[test]
    fn a_version_reads_as_its_release() {
        assert_eq!(release("0.63.2 (abc)"), Some((0, 63)));
        assert_eq!(release("1.0"), Some((1, 0)));
        assert_eq!(release("dev"), None);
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
