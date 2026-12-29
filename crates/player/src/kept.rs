//! One result per song, kept in a folder as a YAML file: `<id>.yaml`, or `<id>-<part>.yaml`
//! where a song has several (the beats of its two ends). The id is made a safe name here.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::names;

/// The names `name` had before `version`: without a number, and with each lower one. A
/// higher one is a newer klang's and stays. None in a relative `cache` (no `HOME`): what
/// lies there is not known to be klang's.
fn earlier(cache: &Path, name: &str, version: u32) -> impl Iterator<Item = String> {
    let numbered = (1..version).map(move |old| format!("{name}-{old}"));
    let names = numbered.chain([name.to_string()]);
    names.filter(|_| cache.is_absolute())
}

/// The folder of one kind of result, named with the version of what makes them. What an
/// earlier one left, also without a version, is of no use and is removed.
pub(crate) fn folder(cache: &Path, name: &str, version: u32) -> PathBuf {
    for old in earlier(cache, name, version) {
        // Mostly not there.
        let _ = std::fs::remove_dir_all(cache.join(old));
    }

    let folder = cache.join(format!("{name}-{version}"));
    // Without the folder results are just not kept.
    let _ = std::fs::create_dir_all(&folder);
    folder
}

/// The file `<name>-<version>.<first ending>`, with `endings` for what lies beside it.
pub(crate) fn file(cache: &Path, name: &str, version: u32, endings: [&str; 2]) -> PathBuf {
    for old in earlier(cache, name, version) {
        for ending in endings {
            // Mostly not there.
            let _ = std::fs::remove_file(cache.join(format!("{old}.{ending}")));
        }
    }
    cache.join(format!("{name}-{version}.{}", endings[0]))
}

/// The file of one result.
pub(crate) struct Slot(PathBuf);

impl Slot {
    pub(crate) fn of(dir: &Path, id: &str) -> Slot {
        Slot(dir.join(format!("{}.yaml", names::safe(id))))
    }

    pub(crate) fn part(dir: &Path, id: &str, part: &str) -> Slot {
        Slot(dir.join(format!("{}-{part}.yaml", names::safe(id))))
    }

    /// What was kept; `None` if nothing was, or the file does not read as a `T`.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Option<T> {
        let text = std::fs::read_to_string(&self.0).ok()?;
        // Written text ends with a line break. Without it the write was cut off, and what
        // is left may still read: `!untrusted no stea`.
        if !text.ends_with('\n') {
            return None;
        }
        serde_norway::from_str(&text).ok()
    }

    /// Keeps `value`; without the folder it is just not kept.
    pub(crate) fn write<T: Serialize + ?Sized>(&self, value: &T) {
        let Ok(text) = serde_norway::to_string(value) else {
            return;
        };

        // Under another name until it is whole. The name is this write's own: two jobs may
        // keep the same result at once.
        static WRITES: AtomicUsize = AtomicUsize::new(0);
        let write = WRITES.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .0
            .with_added_extension(format!("{}-{write}.tmp", std::process::id()));
        let kept = std::fs::write(&temp, text).and_then(|()| std::fs::rename(&temp, &self.0));
        if kept.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lower numbers go with what has none; a higher one is a newer klang's.
    #[test]
    fn a_kept_file_of_an_earlier_version_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let names = [
            "radios.yaml",
            "radios.failed",
            "radios-1.yaml",
            "radios-2.failed",
            "radios-4.yaml",
        ];
        for name in names {
            std::fs::write(dir.path().join(name), "[]").unwrap();
        }
        let kept = file(dir.path(), "radios", 3, ["yaml", "failed"]);

        assert_eq!(kept, dir.path().join("radios-3.yaml"));
        let left: Vec<_> = names
            .iter()
            .filter(|name| dir.path().join(name).exists())
            .collect();
        assert_eq!(left, [&"radios-4.yaml"]);
    }

    /// A server's id cannot leave the folder.
    #[test]
    fn a_slot_stays_in_its_folder() {
        let dir = Path::new("kept");
        for id in ["../../etc/x", "a/b", "/etc/x"] {
            for slot in [Slot::of(dir, id), Slot::part(dir, id, "tail")] {
                assert_eq!(slot.0.parent(), Some(dir), "{id:?} -> {:?}", slot.0);
            }
        }
        assert_eq!(Slot::of(dir, "aB3_-").0, dir.join("aB3_-.yaml"));
        let tail = Slot::part(dir, "aB3_-", "tail");
        assert_eq!(tail.0, dir.join("aB3_--tail.yaml"));
    }

    /// A write cut off by klang's end still reads as YAML: `!untrusted no stea`.
    #[test]
    fn a_cut_off_file_is_not_a_result() {
        let dir = tempfile::tempdir().unwrap();
        let slot = Slot::of(dir.path(), "a");

        for cut in ["", "no stea", "- 0.1\n- 0.1"] {
            std::fs::write(&slot.0, cut).unwrap();
            assert_eq!(slot.read::<serde_norway::Value>(), None, "{cut:?}");
        }
    }

    /// Replaced whole, never written in place: a second name of the old file keeps it.
    #[test]
    fn a_result_replaces_the_file_whole() {
        let dir = tempfile::tempdir().unwrap();
        let slot = Slot::of(dir.path(), "a");
        let old = dir.path().join("old");
        slot.write("first");
        std::fs::hard_link(&slot.0, &old).unwrap();

        slot.write("second");

        assert_eq!(std::fs::read_to_string(&old).unwrap(), "first\n");
        assert_eq!(slot.read::<String>().as_deref(), Some("second"));
        let files = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(files, 2, "no temp file stays");
    }

    /// Without `HOME` the cache is relative: whatever lies there is not klang's to remove.
    #[test]
    fn nothing_is_removed_below_a_relative_folder() {
        let dir = tempfile::tempdir_in(".").unwrap();
        let cache = Path::new(dir.path().file_name().unwrap());
        std::fs::create_dir(cache.join("waves")).unwrap();
        std::fs::write(cache.join("radios.yaml"), "[]").unwrap();

        folder(cache, "waves", 1);
        file(cache, "radios", 1, ["yaml", "failed"]);

        assert!(cache.join("waves").exists());
        assert!(cache.join("radios.yaml").exists());
    }
}
