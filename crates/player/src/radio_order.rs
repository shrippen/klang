//! The person's own order of the internet radios, those of the server and those kept from
//! the globe, in `radio-order.yaml` in klang's data folder. Read before every use; what klang
//! does not know in it stays.
//!
//! ```yaml
//! server: [rd-3, rd-1]                        # the server's ids
//! kept: [9617a958-0601-11e8-ae97-52543be04c81] # as kept in stations.yaml
//! ```
//!
//! A station named comes in that order, one not named below, one named that is gone
//! is passed over.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde_norway::{Mapping, Value};

use crate::keep;

pub(crate) const FILE: &str = "radio-order.yaml";

/// Which of the two lists.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shelf {
    Server,
    Kept,
}

impl Shelf {
    fn key(self) -> &'static str {
        match self {
            Shelf::Server => "server",
            Shelf::Kept => "kept",
        }
    }
}

pub(crate) struct RadioOrder {
    file: PathBuf,
    /// Held while the file is read and written.
    lock: Mutex<()>,
}

impl RadioOrder {
    pub(crate) fn open(file: PathBuf) -> RadioOrder {
        RadioOrder {
            file,
            lock: Mutex::new(()),
        }
    }

    /// Puts `items` in the order of `shelf`; those it does not name keep theirs, below.
    pub(crate) fn sort<T>(&self, shelf: Shelf, items: &mut [T], id: impl Fn(&T) -> &str) {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let file = keep::read_order(&self.file);
        let Some(named) = file.get(shelf.key()).and_then(Value::as_sequence) else {
            return;
        };

        items.sort_by_cached_key(|item| {
            let at = named.iter().position(|one| one.as_str() == Some(id(item)));
            at.unwrap_or(named.len())
        });
    }

    /// Keeps `ids` as the order of `shelf`. An error: the file was not written.
    pub(crate) fn set(&self, shelf: Shelf, ids: &[String]) -> Result<(), String> {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file: Mapping = keep::read_order(&self.file);
        let ids = ids.iter().map(|id| Value::from(id.as_str())).collect();
        file.insert(shelf.key().into(), Value::Sequence(ids));
        keep::write_order(&self.file, &file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(order: &RadioOrder, shelf: Shelf, mut ids: Vec<&'static str>) -> Vec<&'static str> {
        order.sort(shelf, &mut ids, |id| id);
        ids
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    /// New ones below in their own order, gone ones passed over, the lists apart.
    #[test]
    fn named_first_in_their_order() {
        let dir = tempfile::tempdir().unwrap();
        let order = RadioOrder::open(dir.path().join(FILE));
        assert_eq!(sorted(&order, Shelf::Server, vec!["a", "b"]), ["a", "b"]);

        order.set(Shelf::Server, &ids(&["c", "gone", "a"])).unwrap();

        let now = sorted(&order, Shelf::Server, vec!["new", "a", "b", "c"]);
        assert_eq!(now, ["c", "a", "new", "b"]);
        assert_eq!(sorted(&order, Shelf::Kept, vec!["a", "c"]), ["a", "c"]);
    }

    #[test]
    fn what_klang_does_not_know_stays() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, "later: 1\nkept: [x]\n").unwrap();
        let order = RadioOrder::open(file.clone());

        order.set(Shelf::Server, &ids(&["a"])).unwrap();

        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "later: 1\nkept:\n- x\nserver:\n- a\n");
    }
}
