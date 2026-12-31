//! A list from somewhere out there, kept on disk: asked for again only once it is old, and
//! the kept one stands when that fails. For the world's radios and the headphone profiles.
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

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::radios::RadioAge;
use crate::settings::put;

/// After a failed renewal, so a slow or broken server is not waited for again and again.
const PAUSE: Duration = Duration::from_secs(24 * 60 * 60);
/// Written when a renewal failed, so the pause outlives a restart.
pub(super) const FAILED_ENDING: &str = "failed";

/// Why there is no list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Refused {
    /// The person has not said yes.
    NotAllowed,
    Why(String),
}

/// Takes the check for the yes, to ask it before every connection.
pub(super) type Fetch<T> = Box<dyn Fn(&dyn Fn() -> bool) -> Result<Vec<T>, Refused> + Send + Sync>;

/// What is known without the file.
struct Flight<T> {
    /// Since when no renewal is to be tried.
    paused: Option<SystemTime>,
    /// A list that could not be written.
    unsaved: Option<Vec<T>>,
    /// Why the last request failed.
    failed: Option<String>,
}

impl<T> Default for Flight<T> {
    fn default() -> Self {
        Flight {
            paused: None,
            unsaved: None,
            failed: None,
        }
    }
}

pub(super) struct Renewed<T> {
    fetch: Fetch<T>,
    file: PathBuf,
    /// How long a kept list stays young.
    keep_for: Duration,
    /// What the list holds, for the log.
    what: &'static str,
    /// Two who ask at once fetch once.
    flight: Mutex<Flight<T>>,
    /// Requests that failed so far: who waited while it grew asks no second time.
    failures: AtomicU64,
}

impl<T: Clone + Serialize + DeserializeOwned> Renewed<T> {
    pub(super) fn new(
        fetch: Fetch<T>,
        file: PathBuf,
        keep_for: Duration,
        what: &'static str,
    ) -> Renewed<T> {
        Renewed {
            fetch,
            file,
            keep_for,
            what,
            flight: Mutex::default(),
            failures: AtomicU64::new(0),
        }
    }

    /// The kept list is gone, from the disk and from here.
    pub(super) fn remove(&self) {
        // Not waited for: a fetch under way may take minutes.
        if let Ok(mut flight) = self.flight.try_lock() {
            *flight = Flight::default();
        }
        for file in [self.file.clone(), self.file.with_extension(FAILED_ENDING)] {
            match std::fs::remove_file(&file) {
                Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                    log::warn!("kept {} not removed: {why}", self.what);
                }
                _ => {}
            }
        }
    }

    /// Requests that failed so far. Who waits before `records_since` reads it first.
    pub(super) fn failures(&self) -> u64 {
        self.failures.load(Ordering::SeqCst)
    }

    /// `allowed`: the person's yes as it stands now; asked again right before a request.
    pub(super) fn records(
        &self,
        age: RadioAge,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<T>, Refused> {
        self.records_since(self.failures(), age, allowed)
    }

    /// As `records`, for who began to wait when `failures` had failed: a request that failed
    /// since answers them too.
    pub(super) fn records_since(
        &self,
        failures: u64,
        age: RadioAge,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<T>, Refused> {
        if age == RadioAge::Disk {
            return self.kept().ok_or(Refused::Why("no list kept".into()));
        }
        // Not behind a renewal under way.
        if age == RadioAge::Any
            && let Some(records) = self.kept()
        {
            return Ok(records);
        }

        let mut flight = self.flight.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = self.kept().or_else(|| flight.unsaved.clone());
        let failed = self.file.with_extension(FAILED_ENDING);
        let paused = flight.paused.is_some_and(|since| within(since, PAUSE))
            || written_within(&failed, PAUSE);
        if let Some(records) = &kept
            && (age == RadioAge::Any || paused || written_within(&self.file, self.keep_for))
        {
            return Ok(records.clone());
        }
        // Waiting and reading take a while: the yes may be gone by now.
        if !allowed() {
            return Err(Refused::NotAllowed);
        }
        if self.failures() != failures
            && let Some(why) = &flight.failed
        {
            return Err(Refused::Why(why.clone()));
        }

        self.renew(&mut flight, kept, allowed)
    }

    /// Asks for the list; `kept` stands when that fails.
    fn renew(
        &self,
        flight: &mut Flight<T>,
        kept: Option<Vec<T>>,
        allowed: &dyn Fn() -> bool,
    ) -> Result<Vec<T>, Refused> {
        let failed = self.file.with_extension(FAILED_ENDING);
        // Stopped by a no on the way: no failure, so no pause.
        let fetched = match (self.fetch)(allowed) {
            Err(Refused::NotAllowed) => return Err(Refused::NotAllowed),
            Err(Refused::Why(why)) => Err(why),
            Ok(records) => Ok(records),
        };
        let fetched = fetched.and_then(|records| match &kept {
            Some(old) if records.len() < old.len() / 2 => {
                Err(format!("only {} of {} came", records.len(), old.len()))
            }
            _ => Ok(records),
        });
        match fetched {
            Ok(records) => {
                *flight = Flight::default();
                let _ = std::fs::remove_file(&failed);
                if let Err(why) = self.keep(&records) {
                    log::warn!("{} not kept: {why}", self.what);
                    flight.paused = Some(SystemTime::now());
                    flight.unsaved = Some(records.clone());
                }
                Ok(records)
            }
            Err(why) => {
                log::warn!("{} not renewed: {why}", self.what);
                flight.paused = Some(SystemTime::now());
                let _ = put(&failed, "");
                flight.failed = Some(why.clone());
                self.failures.fetch_add(1, Ordering::SeqCst);
                kept.ok_or(Refused::Why(why))
            }
        }
    }

    /// The list in the file; none if there is no file or it cannot be read.
    fn kept(&self) -> Option<Vec<T>> {
        let text = std::fs::read_to_string(&self.file).ok()?;

        serde_json::from_str(&text)
            .inspect_err(|why| log::warn!("kept {}: {why}", self.what))
            .ok()
    }

    fn keep(&self, records: &[T]) -> Result<(), String> {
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
