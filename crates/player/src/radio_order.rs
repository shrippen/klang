//! The person's own order of the internet radios, those of the server and those kept from
//! the globe, in `radio-order.yaml` in klang's data folder. Read before every use; what klang
//! does not know in it stays.
//!
//! ```yaml
//! server: [rd-3, rd-1]                        # the server's ids
//! kept: [9617a958-0601-11e8-ae97-52543be04c81] # as kept in stations.yaml
//! ```
//!
//! A station named comes in that order, one not named below, one named that is not listed
//! is passed over and keeps its place beside its neighbour.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde_norway::{Mapping, Value};

use crate::keep;

pub(crate) const FILE: &str = "radio-order.yaml";
/// Ids kept of one list: more than anyone sorts, and those long gone do not pile up.
const MOST: usize = 500;

/// Which of the two lists.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shelf {
    Server,
    Kept,
}

/// The keys of both lists.
const LISTS: [&str; 2] = ["server", "kept"];

impl Shelf {
    fn key(self) -> &'static str {
        match self {
            Shelf::Server => LISTS[0],
            Shelf::Kept => LISTS[1],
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
        let named = named(&keep::read_order(&self.file, &LISTS), shelf);
        items.sort_by_cached_key(|item| {
            let at = named.iter().position(|one| one == id(item));
            at.unwrap_or(named.len())
        });
    }

    /// Keeps `ids` as the order of `shelf`. An error: the file was not written.
    pub(crate) fn set(&self, shelf: Shelf, ids: &[String]) -> Result<(), String> {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file: Mapping = keep::read_order(&self.file, &LISTS);
        let ids = merged(ids, named(&file, shelf));
        let ids = ids.into_iter().map(Value::from).collect();
        file.insert(shelf.key().into(), Value::Sequence(ids));
        keep::write_order(&self.file, &file)
    }
}

/// The ids the file names for `shelf`; a number typed there is one too.
fn named(file: &Mapping, shelf: Shelf) -> Vec<String> {
    let list = file.get(shelf.key()).and_then(Value::as_sequence);
    let text = |value: &Value| match value {
        Value::String(id) => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    };
    list.into_iter().flatten().filter_map(text).collect()
}

/// `shown` as the person has them, and those of `before` that are not shown, each behind the
/// one it followed.
///
///   before: x a y b c     shown: c a b     ->     x c a y b
fn merged(shown: &[String], before: Vec<String>) -> Vec<String> {
    let mut out = shown.to_vec();
    let mut next = 0;
    for id in before {
        if let Some(found) = out.iter().position(|one| *one == id) {
            next = found + 1;
        } else if out.len() < MOST {
            out.insert(next, id);
            next += 1;
        }
    }
    out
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

    /// A move while a station is not listed (another server, one gone for a while) leaves
    /// it beside its neighbour.
    #[test]
    fn a_move_keeps_the_places_of_those_not_listed() {
        let dir = tempfile::tempdir().unwrap();
        let order = RadioOrder::open(dir.path().join(FILE));
        order
            .set(Shelf::Server, &ids(&["x", "a", "y", "b", "c"]))
            .unwrap();

        order.set(Shelf::Server, &ids(&["c", "a", "b"])).unwrap();

        let now = sorted(&order, Shelf::Server, vec!["a", "b", "c", "x", "y"]);
        assert_eq!(now, ["x", "c", "a", "y", "b"]);
    }

    #[test]
    fn the_file_does_not_grow_without_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let order = RadioOrder::open(file.clone());
        let old: Vec<String> = (0..600).map(|n| format!("old-{n}")).collect();
        order.set(Shelf::Server, &old).unwrap();

        order.set(Shelf::Server, &ids(&["a"])).unwrap();

        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), 1 + 500);
        assert!(text.contains("- a\n"));
    }

    /// Typed by hand, `[2, 1]` are numbers.
    #[test]
    fn a_number_is_an_id() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, "server: [2, 1]\n").unwrap();
        let order = RadioOrder::open(file);

        assert_eq!(sorted(&order, Shelf::Server, vec!["1", "2"]), ["2", "1"]);
    }

    #[test]
    fn what_is_no_list_is_set_aside_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, "server: a, b\n").unwrap();
        let order = RadioOrder::open(file.clone());

        order.set(Shelf::Server, &ids(&["c"])).unwrap();

        let aside = file.with_extension("yaml.unreadable");
        let kept = std::fs::read_to_string(aside).unwrap_or_default();
        assert_eq!(kept, "server: a, b\n");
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
