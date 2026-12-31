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

/// A song of the album played up to this second counts as listening to it. It is the
/// furthest point reached, so a seek past it counts too.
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

/// The list in memory and its file. The file is read on first use, not when this is built:
/// a library that is only built (a test, a failing server) touches no file.
pub(crate) struct Later {
    file: PathBuf,
    list: Mutex<Option<Vec<Noted>>>,
}

impl Later {
    pub(crate) fn open(file: PathBuf) -> Later {
        Later {
            file,
            list: Mutex::new(None),
        }
    }

    /// What the last run left, with what was changed since; a file that cannot be read is
    /// set aside, not written over.
    pub(crate) fn noted(&self) -> Vec<Noted> {
        let Ok(mut list) = self.list.lock() else {
            return Vec::new();
        };
        list.get_or_insert_with(|| keep::read_list(&self.file))
            .clone()
    }

    pub(crate) fn note(&self, album_id: &str, day: i64) -> Result<(), String> {
        self.change(|list| {
            note(list, album_id, day);
            true
        })
    }

    pub(crate) fn unnote(&self, album_id: &str) -> Result<(), String> {
        self.change(|list| unnote(list, album_id))
    }

    pub(crate) fn heard(&self, album_id: &str, seconds: f64) {
        // Nobody waits to hear of it; the log has it.
        let _ = self.change(|list| heard(list, album_id, seconds));
    }

    /// Writes the list when `edit` says it changed; what cannot be written does not change.
    fn change(&self, edit: impl FnOnce(&mut Vec<Noted>) -> bool) -> Result<(), String> {
        let Ok(mut list) = self.list.lock() else {
            return Ok(());
        };
        let list = list.get_or_insert_with(|| keep::read_list(&self.file));
        let mut changed = list.clone();
        if !edit(&mut changed) {
            return Ok(());
        }
        keep::write_list(&self.file, &changed)?;
        *list = changed;
        Ok(())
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
    fn opening_touches_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("later.yaml");
        std::fs::write(&file, "- [not, a, noted").unwrap();

        let later = Later::open(file.clone());
        let kept = file.exists() && !file.with_extension("yaml.unreadable").exists();
        let _ = later.noted();
        let aside = file.with_extension("yaml.unreadable").exists();
        assert!(kept, "set aside by opening");
        assert!(aside, "set aside when first used");
    }

    #[test]
    fn the_list_is_kept_over_a_restart() {
        // the folder is not there yet, as after installing
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("new").join("later.yaml");

        let later = Later::open(file.clone());
        later.note("a", 1).unwrap();
        later.note("b", 2).unwrap();
        later.note("c", 3).unwrap();
        later.unnote("b").unwrap();
        later.heard("c", 90.0);

        let back = Later::open(file).noted();
        assert_eq!(
            back,
            [Noted {
                album_id: "a".into(),
                day: 1
            }]
        );
    }

    #[test]
    fn a_link_stays_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (file, target) = (dir.path().join("later.yaml"), dir.path().join("there.yaml"));
        std::fs::write(&target, "[]").unwrap();
        std::os::unix::fs::symlink(&target, &file).unwrap();

        Later::open(file.clone()).note("a", 1).unwrap();
        assert!(file.symlink_metadata().unwrap().is_symlink());
        assert_eq!(Later::open(target).noted().len(), 1);
    }

    #[test]
    fn what_cannot_be_written_is_not_noted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), PermissionsExt::from_mode(0o500)).unwrap();
        let later = Later::open(dir.path().join("later.yaml"));
        assert!(later.note("a", 1).is_err());
        let noted = later.noted();
        std::fs::set_permissions(dir.path(), PermissionsExt::from_mode(0o700)).unwrap();
        assert_eq!(noted, []);
    }
}
