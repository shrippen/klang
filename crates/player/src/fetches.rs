//! Which songs are local or on their way, so each is downloaded once: voices are asked
//! for several times a second, and a second download of the same song would write into
//! the first one's file.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct Fetches {
    local: HashMap<String, PathBuf>,
    running: HashSet<String>,
}

impl Fetches {
    pub(crate) fn path(&self, id: &str) -> Option<&PathBuf> {
        self.local.get(id)
    }

    /// Whether `id` should be fetched now; if so it counts as on its way.
    pub(crate) fn claim(&mut self, id: &str) -> bool {
        if self.local.contains_key(id) {
            return false;
        }
        self.running.insert(id.to_string())
    }

    pub(crate) fn arrived(&mut self, id: String, path: PathBuf) {
        self.running.remove(&id);
        self.local.insert(id, path);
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
}
