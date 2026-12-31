//! OPRA's headphone profiles: loaded once, kept, renewed at most monthly and only when used
//! (`renewed.rs`), and searched here. What is typed never leaves this computer.
//!
//! ```text
//!  find("hd70") ──▶ book at hand, read within a day? ──no──▶ kept list, or fetch ──▶ index
//!                          └──▶ search ──▶ headphones with their profiles
//! ```

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use klang_opra::{Client, Headphone};

use super::Error;
use super::radios::RadioAge;
use super::renewed::{Fetch, Refused, Renewed};
use crate::find::{Index, Query};
use crate::kept;

/// Of the kept list. It goes up when a `Headphone` means something else.
const VERSION: u32 = 1;
const KEEP_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// A list at hand is looked at again after this: `klangd` may run for weeks.
const LOOK_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

/// The list ready to search.
struct Book {
    list: Vec<Headphone>,
    index: Index,
    read: SystemTime,
}

impl Book {
    fn new(list: Vec<Headphone>) -> Book {
        // Also in one word: "hd70" finds "HD 70", "wh900" finds "WH-900".
        let index = Index::new(list.iter().map(|one| {
            let joined = one.model.chars().filter(|c| c.is_alphanumeric()).collect();
            [one.model.clone(), one.vendor.clone(), joined]
        }));

        Book {
            list,
            index,
            read: SystemTime::now(),
        }
    }

    fn young(&self) -> bool {
        self.read.elapsed().is_ok_and(|age| age < LOOK_AGAIN)
    }
}

/// Where the list is kept in `cache`; lists of earlier versions are removed.
pub(super) fn file(cache: &Path) -> PathBuf {
    kept::file(cache, "headphones", VERSION, ["yaml", "failed"])
}

pub(super) struct Headphones {
    list: Renewed<Headphone>,
    book: Mutex<Option<Arc<Book>>>,
    /// Who reads the list, so it is read once. `forget` does not wait for it.
    reading: Mutex<()>,
}

impl Headphones {
    pub(super) fn new(fetch: Fetch<Headphone>, file: PathBuf) -> Headphones {
        Headphones {
            list: Renewed::new(fetch, file, KEEP_FOR, "headphone profiles"),
            book: Mutex::default(),
            reading: Mutex::default(),
        }
    }

    pub(super) fn opra(file: PathBuf) -> Headphones {
        let fetch = |allowed: &dyn Fn() -> bool| {
            Client::new().fetch(allowed).map_err(|why| match why {
                klang_opra::Error::NotAllowed => Refused::NotAllowed,
                why => Refused::Why(why.to_string()),
            })
        };

        Headphones::new(Box::new(fetch), file)
    }

    /// The headphones that fit `text`, best first, up to `most`.
    pub(super) fn find(
        &self,
        text: &str,
        most: usize,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<Headphone>, Error> {
        if !allowed() {
            return Err(Error::HeadphonesNotAllowed);
        }
        let book = self.book(allowed);
        // Loading takes a while: what came after a no is not kept.
        if !allowed() {
            self.forget();
            return Err(Error::HeadphonesNotAllowed);
        }
        let book = book?;
        let Some(query) = Query::new(text) else {
            return Ok(Vec::new());
        };
        let hits = book.index.search(&query, most);

        Ok(hits.iter().map(|(_, at)| book.list[*at].clone()).collect())
    }

    /// The list is gone from the disk and from memory.
    pub(super) fn forget(&self) {
        *self.held() = None;
        self.list.remove();
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Option<Arc<Book>>> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn book(&self, allowed: &dyn Fn() -> bool) -> Result<Arc<Book>, Error> {
        // Before the wait: a request that fails meanwhile answers this search too.
        let failures = self.list.failures();
        let _one = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(book) = self.held().clone().filter(|book| book.young()) {
            return Ok(book);
        }

        let age = RadioAge::Current;
        let list = self.list.records_since(failures, age, allowed);
        let list = list.map_err(|why| match why {
            Refused::NotAllowed => Error::HeadphonesNotAllowed,
            Refused::Why(why) => Error::Headphones(why),
        })?;
        let book = Arc::new(Book::new(list));
        *self.held() = Some(book.clone());

        Ok(book)
    }
}

#[cfg(test)]
mod tests;
