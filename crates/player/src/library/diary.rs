//! The history day by day, as the library puts it together: klang's log, the server's plays
//! where it tells them, and the songs both name.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use klang_navidrome::{Scrobbled, Song};

use super::{Error, Library};
use crate::diary::{self, Diary, OnlyKlang, SAME_PLAY_S};
use crate::history::{self, Listen};
use crate::source::Source;

/// Songs or albums asked of the server at once.
const AT_ONCE: usize = 8;
/// Asks failing in a row after which the server counts as gone: each may take until the
/// time limit.
const MOST_FAILED: usize = 3;

impl Library {
    /// What was heard on the days `spans` (`(from, to)` in Unix seconds, newest first).
    /// Blocking: one request per album and unknown song; once `wanted` says no, no further.
    pub fn diary(
        &self,
        spans: &[(i64, i64)],
        wanted: &(dyn Fn() -> bool + Sync),
    ) -> Result<Diary, String> {
        let source = self.source().map_err(|why| why.to_string())?;
        let from = spans.iter().map(|span| span.0).min().unwrap_or(0);
        let to = spans.iter().map(|span| span.1).max().unwrap_or(0);
        // A play just outside may be the server's side of one inside, and the other way.
        let near = (from - SAME_PLAY_S)..(to + SAME_PLAY_S);

        let mut log = match source.made_diary() {
            Some(log) => log,
            None => history::read(&self.history)?,
        };
        log.retain(|listen| listen.at.is_some_and(|at| near.contains(&at)));
        let (server, only_klang) = server_plays(source, near.start, near.end);

        let songs = songs_of(source, &log, &server, wanted).map_err(|why| why.to_string())?;
        let plays = diary::merge(&log, &server, &songs);

        Ok(Diary {
            days: diary::days(&plays, &songs, spans),
            only_klang,
        })
    }
}

/// The server's plays, or why there are none.
fn server_plays(source: &dyn Source, from: i64, to: i64) -> (Vec<Scrobbled>, Option<OnlyKlang>) {
    let asked = match source.login_needs_yes() {
        Ok(Some(address)) => return (Vec::new(), Some(OnlyKlang::Plain(address))),
        Ok(None) => source.scrobbled(from, to),
        Err(why) => Err(why),
    };
    match asked {
        Ok(plays) => (plays, None),
        Err(Error::NotFound) => (Vec::new(), Some(OnlyKlang::TooOld)),
        Err(why) => (Vec::new(), Some(OnlyKlang::Failed(why.to_string()))),
    }
}

/// The songs the log and the server's plays name, by id; one the server no longer has is left out. Those of the
/// albums klang logged come an album at a time, the rest one by one.
fn songs_of(
    source: &dyn Source,
    log: &[Listen],
    server: &[Scrobbled],
    wanted: &(dyn Fn() -> bool + Sync),
) -> Result<HashMap<String, Song>, Error> {
    let albums: HashSet<&str> = log
        .iter()
        .map(|listen| listen.album_id.as_str())
        .filter(|id| !id.is_empty())
        .collect();
    let (tracks, lost_album) = at_once(albums.into_iter().collect(), wanted, |id| {
        source.album(id).map(|(_, tracks)| tracks)
    })?;
    let mut songs: HashMap<String, Song> = tracks
        .into_iter()
        .flatten()
        .map(|song| (song.id.clone(), song))
        .collect();

    let logged = log.iter().filter_map(|listen| listen.song_id.as_deref());
    let counted = server.iter().map(|play| play.song_id.as_str());
    let unknown: HashSet<&str> = logged
        .chain(counted)
        .filter(|id| !songs.contains_key(*id))
        .collect();
    let unknown = unknown.into_iter().collect();
    let (found, lost_song) = at_once(unknown, wanted, |id| source.song(id))?;
    songs.extend(found.into_iter().map(|song| (song.id.clone(), song)));

    // Whatever came is shown; a failure is told only if nothing did.
    match lost_album.or(lost_song) {
        Some(why) if songs.is_empty() => Err(why),
        _ => Ok(songs),
    }
}

/// What `fetch` gives for each of `ids`, up to `AT_ONCE` at a time, and the last failure
/// passed over: what fails is left out. An error only if `MOST_FAILED` failed in a row. A
/// gone id is no failure.
fn at_once<T: Send>(
    ids: Vec<&str>,
    wanted: &(dyn Fn() -> bool + Sync),
    fetch: impl Fn(&str) -> Result<T, Error> + Sync,
) -> Result<(Vec<T>, Option<Error>), Error> {
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let given_up = AtomicBool::new(false);
    let work = || {
        let mut found = Vec::new();
        let mut error = None;
        while wanted() && !given_up.load(Ordering::Relaxed) {
            let Some(id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            match fetch(id) {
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
        let workers: Vec<_> = (0..AT_ONCE.min(ids.len()))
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

    match error {
        Some(why) if given_up.into_inner() => Err(why),
        passed => Ok((found, passed)),
    }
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
        let (mut found, passed) = found.unwrap();
        assert_eq!(passed, Some(away()));
        found.sort();
        assert_eq!(found, ["a", "b"]);
    }

    /// A server that stopped answering is not asked for every song of 90 days.
    #[test]
    fn a_dead_server_is_given_up() {
        let asked = AtomicUsize::new(0);
        let ids = vec!["x"; 200];
        let found: Result<(Vec<()>, Option<Error>), Error> = at_once(ids, &|| true, |_| {
            asked.fetch_add(1, Ordering::Relaxed);
            Err(away())
        });
        assert_eq!(found, Err(away()));
        assert!(asked.into_inner() <= MOST_FAILED + AT_ONCE);
    }
}
