//! The kept list of the internet radios of the world: asked from Radio Browser at most once
//! a week, and the old one stands when that fails (`renewed.rs`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use klang_radiobrowser::{Client, Record};

use super::Error;
#[cfg(test)]
use super::renewed::FAILED_ENDING;
use super::renewed::{Refused, Renewed};
use crate::kept;

/// Of the kept list. It goes up when a `Record` means something else.
const VERSION: u32 = 1;
#[cfg(test)]
pub(super) const RADIOS_FILE: &str = "radios-1.yaml";
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// How old the kept list may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioAge {
    /// Renewed weekly.
    Current,
    /// Whatever is on disk, without a wait; asked for only if there is none.
    Any,
    /// Whatever is on disk; never asked for.
    Disk,
}

/// Takes the check for the yes, to ask it before every connection.
type Fetch =
    Box<dyn Fn(&dyn Fn() -> bool) -> Result<Vec<Record>, klang_radiobrowser::Error> + Send + Sync>;

/// Where the list is kept in `cache`; lists of earlier versions are removed.
pub(super) fn file(cache: &Path) -> PathBuf {
    kept::file(cache, "radios", VERSION, ["yaml", "failed"])
}

pub(super) struct Radios(Renewed<Record>);

impl Radios {
    pub(super) fn new(fetch: Fetch, file: PathBuf) -> Radios {
        let fetch = move |allowed: &dyn Fn() -> bool| {
            fetch(allowed).map_err(|why| match why {
                klang_radiobrowser::Error::NotAllowed => Refused::NotAllowed,
                why => Refused::Why(why.to_string()),
            })
        };
        let list = Renewed::new(Box::new(fetch), file, KEEP_FOR, "internet radios");

        Radios(list)
    }

    pub(super) fn browser(file: PathBuf) -> Radios {
        Radios::new(Box::new(|allowed| Client::new().fetch(allowed)), file)
    }

    /// `allowed`: the person's yes as it stands now; asked again right before a request.
    pub(super) fn records(
        &self,
        age: RadioAge,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<Record>, Error> {
        self.0.records(age, allowed).map_err(|why| match why {
            Refused::NotAllowed => Error::RadioNotAllowed,
            Refused::Why(why) => Error::Radio(why),
        })
    }
}

#[cfg(test)]
mod tests;
