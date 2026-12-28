//! Which songs the voices have local or on their way, so asking for voices four times a
//! second does not start a download thread each time. That a song is downloaded only
//! once is the library's job (`cache.rs`).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_engine::Growing;

/// A file that fails this soon after its fresh download arrived is broken; later it was likely
/// trimmed away again.
const FRESH: Duration = Duration::from_secs(120);

/// What a file that would not play means.
#[derive(Debug, PartialEq)]
pub(crate) enum Unplayable {
    /// First time: likely trimmed away or cut short; it is fetched again.
    Again,
    /// Failed again before the fresh file arrived: wait for it.
    Pending,
    /// Fresh from the server and still unplayable: broken; the voices leave it out.
    Broken,
}

#[derive(Default)]
pub(crate) struct Fetches {
    local: HashMap<String, PathBuf>,
    /// Songs whose local file may still be written (a download the person plays already).
    growing: HashMap<String, Growing>,
    running: HashSet<String>,
    /// Songs fetched again because their file would not play: when the fresh file
    /// arrived, or `None` while it is on its way.
    retried: HashMap<String, Option<Instant>>,
    /// Songs whose fresh file would not play either.
    broken: HashSet<String>,
}

impl Fetches {
    pub(crate) fn path(&self, id: &str) -> Option<&PathBuf> {
        self.local.get(id)
    }

    /// The handle on the file of `id` while it may still be written.
    pub(crate) fn growing(&self, id: &str) -> Option<Growing> {
        self.growing.get(id).cloned()
    }

    /// Whether `id` is on its way: fetched, or fetched again after it would not play.
    pub(crate) fn pending(&self, id: &str) -> bool {
        self.running.contains(id) || matches!(self.retried.get(id), Some(None))
    }

    /// Whether `id` should be fetched now; if so it counts as on its way.
    pub(crate) fn claim(&mut self, id: &str) -> bool {
        if self.local.contains_key(id) || self.broken.contains(id) {
            return false;
        }
        self.running.insert(id.to_string())
    }

    /// The person asks for the song by name: a broken one gets another chance.
    pub(crate) fn forgive(&mut self, id: &str) {
        if self.broken.remove(id) {
            self.retried.remove(id);
        }
    }

    #[cfg(test)]
    pub(crate) fn arrived(&mut self, id: String, path: PathBuf) {
        self.arrived_at(id, path, None, Instant::now());
    }

    /// As `arrived`, at `now`, `growing` if its file is still being written. A song fetched
    /// again after a failure is fresh from here.
    pub(crate) fn arrived_at(
        &mut self,
        id: String,
        path: PathBuf,
        growing: Option<Growing>,
        now: Instant,
    ) {
        self.running.remove(&id);
        match growing {
            Some(growing) => self.growing.insert(id.clone(), growing),
            None => self.growing.remove(&id),
        };
        if let Some(at) = self.retried.get_mut(&id) {
            *at = Some(now);
        }
        self.local.insert(id, path);
    }

    /// The song's file would not play.
    pub(crate) fn unplayable(&mut self, id: &str, now: Instant) -> Unplayable {
        self.local.remove(id);
        self.growing.remove(id);
        match self.retried.get(id) {
            Some(None) => Unplayable::Pending,
            Some(Some(at)) if now.duration_since(*at) < FRESH => {
                self.broken.insert(id.to_string());
                Unplayable::Broken
            }
            _ => {
                self.retried.insert(id.to_string(), None);
                Unplayable::Again
            }
        }
    }

    /// Whether it is being fetched anew after it would not play.
    pub(crate) fn again(&self, id: &str) -> bool {
        matches!(self.retried.get(id), Some(None))
    }

    /// A download that failed may be tried again; it is no longer on its way.
    pub(crate) fn failed(&mut self, id: &str) {
        self.running.remove(id);
        self.growing.remove(id);
        if matches!(self.retried.get(id), Some(None)) {
            self.retried.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_is_fetched_once_until_it_fails() {
        let mut fetches = Fetches::default();
        assert!(fetches.claim("a"));
        assert!(
            !fetches.claim("a"),
            "a second download of a song on its way"
        );

        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        assert!(!fetches.claim("a"), "a local song fetched again");
        assert_eq!(fetches.path("a"), Some(&PathBuf::from("a.flac")));

        assert!(fetches.claim("b"));
        fetches.failed("b");
        assert!(fetches.claim("b"), "a failed song cannot be tried again");
    }

    #[test]
    fn an_unplayable_song_is_fetched_again_once_then_left_out() {
        let mut fetches = Fetches::default();
        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        let start = Instant::now();
        assert_eq!(fetches.unplayable("a", start), Unplayable::Again);
        assert_eq!(fetches.path("a"), None);
        assert!(fetches.claim("a"), "a song that may be fine is locked");

        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        assert_eq!(
            fetches.unplayable("a", start + Duration::from_secs(5)),
            Unplayable::Broken
        );
        assert!(
            !fetches.claim("a"),
            "a broken song is fetched again and again"
        );
    }

    #[test]
    fn a_song_trimmed_away_twice_in_a_long_session_is_not_broken() {
        // Long after its fresh download, a missing file is the cache again, not the song.
        let mut fetches = Fetches::default();
        let start = Instant::now();
        assert_eq!(fetches.unplayable("a", start), Unplayable::Again);
        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        let later = start + Duration::from_secs(3600);
        assert_eq!(fetches.unplayable("a", later), Unplayable::Again);
        assert!(fetches.claim("a"));
    }

    #[test]
    fn a_slow_fresh_download_still_counts_as_fresh() {
        // The two minutes run from the fresh file's arrival, not from the first failure.
        let mut fetches = Fetches::default();
        let start = Instant::now();
        assert_eq!(fetches.unplayable("a", start), Unplayable::Again);
        let arrived = start + Duration::from_secs(600);
        fetches.arrived_at("a".into(), PathBuf::from("a.flac"), None, arrived);
        assert_eq!(
            fetches.unplayable("a", arrived + Duration::from_secs(1)),
            Unplayable::Broken,
            "a broken file is fetched again and again"
        );
    }

    #[test]
    fn a_failure_before_the_fresh_file_arrived_is_not_broken() {
        // Played again from the old path while the new download runs: still pending.
        let mut fetches = Fetches::default();
        let start = Instant::now();
        assert_eq!(fetches.unplayable("a", start), Unplayable::Again);
        assert_eq!(
            fetches.unplayable("a", start + Duration::from_secs(1)),
            Unplayable::Pending
        );
    }
}
