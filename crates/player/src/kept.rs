//! One result per song, kept in a folder as a YAML file: `<id>.yaml`, or `<id>-<part>.yaml`
//! where a song has several (the beats of its two ends). The id is made a safe name here.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::names;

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
        serde_norway::from_str(&text).ok()
    }

    /// Keeps `value`; without the folder it is just not kept.
    pub(crate) fn write<T: Serialize + ?Sized>(&self, value: &T) {
        if let Ok(text) = serde_norway::to_string(value) {
            let _ = std::fs::write(&self.0, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
