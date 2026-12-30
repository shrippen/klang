//! The kept list of the internet radios of the world: asked from Radio Browser at most once
//! a week, and the old one stands when that fails.
//!
//! ```text
//!  records() ──▶ kept, and young or lately failed? ──▶ yes: the kept list
//!                      └─ no ──▶ fetch ──▶ kept anew
//!                                  └─ fails, or half the list is gone ──▶ the kept list
//!                                     (next try a day later), else the error
//! ```
//!
//! The file is YAML in its JSON form: a whole list (70 000 stations) reads in well under a
//! second so, and takes seconds as block YAML.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use klang_radiobrowser::{Client, Record};

use super::Error;
use crate::kept;
use crate::settings::put;

/// Of the kept list. It goes up when a `Record` means something else.
const VERSION: u32 = 1;
#[cfg(test)]
pub(super) const RADIOS_FILE: &str = "radios-1.yaml";
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// After a failed renewal, so a slow or broken server is not waited for again and again.
const PAUSE: Duration = Duration::from_secs(24 * 60 * 60);
/// Written when a renewal failed, so the pause outlives a restart.
const FAILED_ENDING: &str = "failed";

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

/// What is known without the file.
#[derive(Default)]
struct Flight {
    /// Since when no renewal is to be tried.
    paused: Option<SystemTime>,
    /// A list that could not be written.
    unsaved: Option<Vec<Record>>,
    /// Why the last request failed.
    failed: Option<String>,
}

/// Where the list is kept in `cache`; lists of earlier versions are removed.
pub(super) fn file(cache: &Path) -> PathBuf {
    kept::file(cache, "radios", VERSION, ["yaml", FAILED_ENDING])
}

pub(super) struct Radios {
    fetch: Fetch,
    file: PathBuf,
    /// Two who ask at once fetch once.
    flight: Mutex<Flight>,
    /// Requests that failed so far: who waited while it grew asks no second time.
    failures: AtomicU64,
}

impl Radios {
    pub(super) fn new(fetch: Fetch, file: PathBuf) -> Radios {
        Radios {
            fetch,
            file,
            flight: Mutex::default(),
            failures: AtomicU64::new(0),
        }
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
        if age == RadioAge::Disk {
            return self.kept().ok_or(Error::Radio("no list kept".into()));
        }
        // Not behind a renewal under way.
        if age == RadioAge::Any
            && let Some(records) = self.kept()
        {
            return Ok(records);
        }

        let failures = self.failures.load(Ordering::SeqCst);
        let mut flight = self.flight.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.kept().or_else(|| flight.unsaved.clone());
        let failed = self.file.with_extension(FAILED_ENDING);
        let paused = flight.paused.is_some_and(|since| within(since, PAUSE))
            || written_within(&failed, PAUSE);
        if let Some(records) = &kept
            && (age == RadioAge::Any || paused || written_within(&self.file, KEEP_FOR))
        {
            return Ok(records.clone());
        }
        // Waiting and reading take a while: the yes may be gone by now.
        if !allowed() {
            return Err(Error::RadioNotAllowed);
        }
        if self.failures.load(Ordering::SeqCst) != failures
            && let Some(why) = &flight.failed
        {
            return Err(Error::Radio(why.clone()));
        }

        self.renew(&mut flight, kept, allowed)
    }

    /// Asks for the list; `kept` stands when that fails.
    fn renew(
        &self,
        flight: &mut Flight,
        kept: Option<Vec<Record>>,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<Record>, Error> {
        let failed = self.file.with_extension(FAILED_ENDING);
        // Stopped by a no on the way: no failure, so no pause.
        let fetched = match (self.fetch)(allowed) {
            Err(klang_radiobrowser::Error::NotAllowed) => return Err(Error::RadioNotAllowed),
            answer => answer.map_err(|why| why.to_string()),
        };
        let fetched = fetched.and_then(|records| match &kept {
            Some(old) if records.len() < old.len() / 2 => Err(format!(
                "only {} of {} stations came",
                records.len(),
                old.len()
            )),
            _ => Ok(records),
        });
        match fetched {
            Ok(records) => {
                *flight = Flight::default();
                let _ = std::fs::remove_file(&failed);
                if let Err(why) = self.keep(&records) {
                    log::warn!("internet radios not kept: {why}");
                    flight.paused = Some(SystemTime::now());
                    flight.unsaved = Some(records.clone());
                }
                Ok(records)
            }
            Err(why) => {
                log::warn!("internet radios not renewed: {why}");
                flight.paused = Some(SystemTime::now());
                let _ = put(&failed, "");
                flight.failed = Some(why.clone());
                self.failures.fetch_add(1, Ordering::SeqCst);
                kept.ok_or(Error::Radio(why))
            }
        }
    }

    /// The list in the file; none if there is no file or it cannot be read.
    fn kept(&self) -> Option<Vec<Record>> {
        let text = std::fs::read_to_string(&self.file).ok()?;

        serde_json::from_str(&text)
            .inspect_err(|why| log::warn!("kept internet radios: {why}"))
            .ok()
    }

    fn keep(&self, records: &[Record]) -> Result<(), String> {
        let text = serde_json::to_string(records).map_err(|why| why.to_string())?;

        put(&self.file, &text).map_err(|why| why.to_string())
    }
}

/// Less than `age` ago. A time in the future counts as longer ago.
fn within(since: SystemTime, age: Duration) -> bool {
    since.elapsed().is_ok_and(|passed| passed < age)
}

fn written_within(file: &Path, age: Duration) -> bool {
    let written = std::fs::metadata(file).and_then(|file| file.modified());

    written.is_ok_and(|at| within(at, age))
}

#[cfg(test)]
mod tests;
