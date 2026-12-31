//! The plays still to be told (`core::Outbox`): kept in `unsent.yaml` beside the listening
//! log, told one at a time in the pool.
//!
//! One at a time also across players: opened anew, one must not look up a play the closed
//! one is still sending, so each file has its turn in the process; a job of a closed player
//! that waited sends nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Instant;

use crossbeam_channel::{Receiver, Sender};

use crate::core::{Outbox, Outcome, Unsent};
use crate::keep;
use crate::library::Library;
use crate::pool::Pool;
use crate::settings::SettingsCell;

/// What the jobs tell back.
pub(super) enum News {
    Tried(Outcome),
    /// The server answered something else.
    Answers,
}

/// Whose turn it is to send what a file holds.
type Turn = Arc<Mutex<()>>;

fn turn_of(file: &Path) -> Turn {
    static TURNS: LazyLock<Mutex<HashMap<PathBuf, Turn>>> = LazyLock::new(Mutex::default);
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);

    turns.entry(file.to_path_buf()).or_default().clone()
}

pub(super) struct Mail {
    library: Library,
    /// None: no server to tell later, plays are not kept.
    outbox: Option<Outbox>,
    file: PathBuf,
    news: (Sender<News>, Receiver<News>),
    turn: Turn,
    /// Until the player closes.
    open: Arc<AtomicBool>,
    /// Plays the file would not take: told once, as they are.
    unkept: Vec<Unsent>,
}

impl Mail {
    pub(super) fn new(library: Library) -> Mail {
        let file = library.history_file().with_file_name(keep::UNSENT_FILE);
        let account = library.account();
        let outbox = account.map(|account| Outbox::new(account, keep::read_unsent(&file)));

        Mail {
            library,
            outbox,
            turn: turn_of(&file),
            file,
            news: crossbeam_channel::unbounded(),
            open: Arc::new(AtomicBool::new(true)),
            unkept: Vec::new(),
        }
    }

    pub(super) fn news(&self) -> Sender<News> {
        self.news.0.clone()
    }

    /// The song `id` counted at `at` (Unix seconds). Written down before it is sent: klang
    /// may close meanwhile. Where that fails it is told once and not kept.
    pub(super) fn counted(&mut self, id: String, at: i64) {
        let Some(outbox) = &mut self.outbox else {
            return;
        };
        outbox.add(id, at);
        if keep(&self.file, outbox) == Kept::No {
            self.unkept.extend(outbox.take_newest());
        }
    }

    /// Takes in what came and sends what is due. `settings` say where the person allowed the
    /// password to go over http, which the server's list needs.
    pub(super) fn tick(&mut self, pool: &Pool, settings: &SettingsCell) {
        for play in std::mem::take(&mut self.unkept) {
            let library = self.library.clone();
            pool.run(move || {
                if library.tell(&play) != Outcome::Done {
                    log::warn!("scrobble: lost, it could not be written down");
                }
            });
        }
        let Some(outbox) = &mut self.outbox else {
            return;
        };
        let now = Instant::now();
        let mut changed = false;
        for news in self.news.1.try_iter() {
            match news {
                News::Tried(outcome) => {
                    let given_up = outbox.done(outcome, now);
                    if given_up > 0 {
                        log::warn!("scrobble: {given_up} given up, the server cannot say");
                    }
                    changed = true;
                }
                News::Answers => outbox.heard(),
            }
        }
        let Some(play) = outbox.next(now) else {
            if changed {
                keep(&self.file, outbox);
            }
            return;
        };
        // Kept as sent before it leaves: else each start would send it again.
        if keep(&self.file, outbox) == Kept::No {
            outbox.done(Outcome::Unsent, now);
            return;
        }

        let (library, news) = (self.library.clone(), self.news.0.clone());
        let (turn, open) = (self.turn.clone(), self.open.clone());
        let yes = settings.get().navidrome.plain_login;
        pool.run(move || {
            let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
            if !open.load(Ordering::Acquire) {
                return;
            }
            library.allow_plain_login(&yes);
            report(&news, || library.tell(&play));
        });
    }
}

impl Drop for Mail {
    fn drop(&mut self) {
        self.open.store(false, Ordering::Release);
    }
}

/// Tells of a try whatever becomes of its job, a panic included: without an answer the
/// outbox would send nothing more.
struct Answer<'a> {
    news: &'a Sender<News>,
    outcome: Outcome,
}

impl Drop for Answer<'_> {
    fn drop(&mut self) {
        let _ = self.news.send(News::Tried(self.outcome));
    }
}

/// Tries, and tells what came of it.
fn report(news: &Sender<News>, attempt: impl FnOnce() -> Outcome) {
    let mut answer = Answer {
        news,
        outcome: Outcome::Away,
    };
    answer.outcome = attempt();
}

/// Whether the file holds the list as it is now.
#[derive(PartialEq)]
enum Kept {
    Yes,
    No,
}

/// A failure is logged by the writer.
fn keep(file: &Path, outbox: &Outbox) -> Kept {
    match keep::write_unsent(file, outbox.plays()) {
        Ok(()) => Kept::Yes,
        Err(_) => Kept::No,
    }
}

#[cfg(test)]
mod tests;
