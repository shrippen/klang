//! The kept list of the internet radios of the world: asked from Radio Browser at most once
//! a week, and the old one stands when that fails.
//!
//! ```text
//!  records() ──▶ kept and young? ──▶ yes: the file
//!                      └─ no ──▶ fetch ──▶ kept anew
//!                                  └─ fails ──▶ the old file, else the error
//! ```
//!
//! The file is YAML in its JSON form: a whole list (70 000 stations) reads in well under a
//! second so, and takes seconds as block YAML.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use klang_radiobrowser::{Client, Record};

use super::Error;
use crate::settings::put;

pub(super) const RADIOS_FILE: &str = "radios.yaml";
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

type Fetch = Box<dyn Fn() -> Result<Vec<Record>, klang_radiobrowser::Error> + Send + Sync>;

pub(super) struct Radios {
    fetch: Fetch,
    file: PathBuf,
    /// Two who ask at once fetch once.
    flight: Mutex<()>,
}

impl Radios {
    pub(super) fn new(fetch: Fetch, file: PathBuf) -> Radios {
        Radios {
            fetch,
            file,
            flight: Mutex::default(),
        }
    }

    pub(super) fn browser(file: PathBuf) -> Radios {
        Radios::new(Box::new(|| Client::new().fetch()), file)
    }

    pub(super) fn records(&self) -> Result<Vec<Record>, Error> {
        let _one = self.flight.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.kept();
        if let Some(records) = &kept
            && self.young()
        {
            return Ok(records.clone());
        }

        match (self.fetch)() {
            Ok(records) => {
                // Not kept is not fatal: it is asked for again next time.
                if let Err(why) = self.keep(&records) {
                    log::warn!("internet radios not kept: {why}");
                }
                Ok(records)
            }
            Err(why) => kept.ok_or_else(|| Error::Radio(why.to_string())),
        }
    }

    /// The list in the file; none if there is no file or it cannot be read.
    fn kept(&self) -> Option<Vec<Record>> {
        let text = std::fs::read_to_string(&self.file).ok()?;

        serde_json::from_str(&text)
            .inspect_err(|why| log::warn!("kept internet radios: {why}"))
            .ok()
    }

    /// Written less than `KEEP_FOR` ago. A time in the future counts as old.
    fn young(&self) -> bool {
        let written = std::fs::metadata(&self.file).and_then(|file| file.modified());

        written.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < KEEP_FOR))
    }

    fn keep(&self, records: &[Record]) -> Result<(), String> {
        let text = serde_json::to_string(records).map_err(|why| why.to_string())?;

        put(&self.file, &text).map_err(|why| why.to_string())
    }
}

#[cfg(test)]
mod tests;
