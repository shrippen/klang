//! The albums the person put aside to hear later: a YAML list in `later.yaml` beside the
//! queue, newest first, each with the day it was noted. An album leaves it when the person
//! takes it off or when a song of it was heard for a real part.
//!
//! ```yaml
//! - { album-id: al-1, day: 20800 }
//! ```

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::keep;

/// A song heard this long counts as listening to its album.
const HEARD_S: f64 = 30.0;

/// An album put aside, and the day (days since 1970-01-01) it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Noted {
    pub album_id: String,
    pub day: i64,
}

/// Puts `album_id` first; noted before, it moves up and takes the new day.
pub(crate) fn note(list: &mut Vec<Noted>, album_id: &str, day: i64) {
    list.retain(|noted| noted.album_id != album_id);
    list.insert(
        0,
        Noted {
            album_id: album_id.to_string(),
            day,
        },
    );
}

/// Whether the list changed.
pub(crate) fn unnote(list: &mut Vec<Noted>, album_id: &str) -> bool {
    let before = list.len();
    list.retain(|noted| noted.album_id != album_id);
    list.len() != before
}

/// A song of `album_id` heard for `seconds`: whether that took the album off the list.
pub(crate) fn heard(list: &mut Vec<Noted>, album_id: &str, seconds: f64) -> bool {
    seconds >= HEARD_S && unnote(list, album_id)
}

/// The list in memory and its file.
pub(crate) struct Later {
    file: PathBuf,
    list: Mutex<Vec<Noted>>,
}

impl Later {
    /// What the last run left; a file that cannot be read is set aside, not written over.
    pub(crate) fn open(file: PathBuf) -> Later {
        let list = keep::read_list(&file);
        Later {
            file,
            list: Mutex::new(list),
        }
    }

    pub(crate) fn noted(&self) -> Vec<Noted> {
        self.list
            .lock()
            .map(|list| list.clone())
            .unwrap_or_default()
    }

    pub(crate) fn note(&self, album_id: &str, day: i64) {
        self.change(|list| {
            note(list, album_id, day);
            true
        });
    }

    pub(crate) fn unnote(&self, album_id: &str) {
        self.change(|list| unnote(list, album_id));
    }

    pub(crate) fn heard(&self, album_id: &str, seconds: f64) {
        self.change(|list| heard(list, album_id, seconds));
    }

    /// Writes the list when `edit` says it changed.
    fn change(&self, edit: impl FnOnce(&mut Vec<Noted>) -> bool) {
        let Ok(mut list) = self.list.lock() else {
            return;
        };
        if edit(&mut list) {
            keep::write_list(&self.file, &list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[Noted]) -> Vec<&str> {
        list.iter().map(|noted| noted.album_id.as_str()).collect()
    }

    #[test]
    fn the_newest_comes_first_and_a_repeat_moves_up() {
        let mut list = Vec::new();
        note(&mut list, "a", 1);
        note(&mut list, "b", 2);
        note(&mut list, "a", 3);
        assert_eq!(ids(&list), ["a", "b"]);
        assert_eq!(list[0].day, 3);
    }

    #[test]
    fn unnoting_tells_whether_it_was_there() {
        let mut list = Vec::new();
        note(&mut list, "a", 1);
        assert!(unnote(&mut list, "a"));
        assert!(!unnote(&mut list, "a"));
        assert!(list.is_empty());
    }

    #[test]
    fn only_a_real_part_heard_takes_an_album_off() {
        let mut list = Vec::new();
        note(&mut list, "a", 1);
        assert!(!heard(&mut list, "a", HEARD_S - 1.0), "skipped");
        assert!(!heard(&mut list, "b", 600.0), "another album");
        assert!(heard(&mut list, "a", HEARD_S));
        assert!(list.is_empty());
    }

    #[test]
    fn the_list_is_kept_over_a_restart() {
        let dir = std::env::temp_dir().join(format!("klang-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("later.yaml");

        let later = Later::open(file.clone());
        later.note("a", 1);
        later.note("b", 2);
        later.note("c", 3);
        later.unnote("b");
        later.heard("c", 90.0);

        let back = Later::open(file).noted();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            back,
            [Noted {
                album_id: "a".into(),
                day: 1
            }]
        );
    }
}
