//! Which songs are local or on their way, so each is downloaded once: voices are asked
//! for several times a second, and a second download of the same song would write into
//! the first one's file.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// What to do for a song that should play.
#[derive(Debug, PartialEq)]
pub(crate) enum Ask {
    /// It is local: play it.
    Local(PathBuf),
    /// Another download brings it: wait for that one.
    OnItsWay,
    /// Fetch it now (it counts as on its way).
    Fetch,
    /// It could not be decoded before: leave it out.
    Spoiled,
}

#[derive(Default)]
pub(crate) struct Fetches {
    local: HashMap<String, PathBuf>,
    running: HashSet<String>,
    spoiled: HashSet<String>,
}

impl Fetches {
    pub(crate) fn path(&self, id: &str) -> Option<&PathBuf> {
        self.local.get(id)
    }

    /// Whether `id` should be fetched now; if so it counts as on its way.
    pub(crate) fn claim(&mut self, id: &str) -> bool {
        self.ask(id) == Ask::Fetch
    }

    pub(crate) fn arrived(&mut self, id: String, path: PathBuf) {
        self.running.remove(&id);
        self.local.insert(id, path);
    }

    /// One place to ask before playing a song, so no path downloads it twice.
    pub(crate) fn ask(&mut self, id: &str) -> Ask {
        if self.spoiled.contains(id) {
            return Ask::Spoiled;
        }
        if let Some(path) = self.local.get(id) {
            return Ask::Local(path.clone());
        }
        match self.running.insert(id.to_string()) {
            true => Ask::Fetch,
            false => Ask::OnItsWay,
        }
    }

    /// The song's file could not be decoded: forget it, leave it out from now on. True the
    /// first time, so it is reported once.
    pub(crate) fn spoil(&mut self, id: &str) -> bool {
        self.local.remove(id);
        self.spoiled.insert(id.to_string())
    }

    /// A download that failed may be tried again.
    pub(crate) fn failed(&mut self, id: &str) {
        self.running.remove(id);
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
    fn asking_twice_never_fetches_twice() {
        let mut fetches = Fetches::default();
        assert_eq!(fetches.ask("a"), Ask::Fetch);
        assert_eq!(fetches.ask("a"), Ask::OnItsWay);
        assert!(!fetches.claim("a"), "the voices would fetch it again");

        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        assert_eq!(fetches.ask("a"), Ask::Local(PathBuf::from("a.flac")));
    }

    #[test]
    fn a_spoiled_song_is_reported_once_and_left_out() {
        let mut fetches = Fetches::default();
        fetches.arrived("a".into(), PathBuf::from("a.flac"));
        assert!(fetches.spoil("a"));
        assert!(!fetches.spoil("a"), "reported again");
        assert_eq!(fetches.ask("a"), Ask::Spoiled);
        assert!(!fetches.claim("a"));
        assert_eq!(fetches.path("a"), None);
    }
}
