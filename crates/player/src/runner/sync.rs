//! The queue and the server: looks at what it holds, saves what is here. Every talk is a
//! job; the runner takes its end in at the next tick. Only the last one waits, and shortly.
//!
//! ```text
//!   open, a window comes ──▶ Look ─────────────┐
//!   song, pause, stop, end, quit ──▶ Save ──▶ look first ──▶ news? ──▶ listed, not saved
//!                                                             └─ none ──▶ saved
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossbeam_channel::Receiver;

use super::Runner;
use crate::core::{Input, Kept, Queue};
use crate::date::clock_now;
use crate::keep;
use crate::library::{Error, Library};
use crate::serverqueue::{
    self, LOOK_EVERY, Mark, News, SAVE_EVERY, STATE_FILE, Sound, Stamp, State,
};

/// How long closing waits for the server at most.
const QUIT_WAIT: Duration = Duration::from_secs(2);

pub(super) struct Sync {
    file: PathBuf,
    state: State,
    /// The last change here as the run began: what "newer" means before a first save.
    since: i64,
    device: String,
    /// What was last looked at for a change.
    queue: Arc<Queue>,
    sound: Sound,
    mark: Mark,
    /// What the server holds of this device, or the queue this run began with.
    sent: Stamp,
    /// A change waits to be saved.
    pending: bool,
    look_due: bool,
    looked: Option<Instant>,
    saved: Option<Instant>,
    job: Option<Receiver<Done>>,
    server: Server,
}

/// How the server last took it.
#[derive(Clone, Copy, PartialEq)]
enum Server {
    Answers,
    /// No answer: asked again at the next occasion, without another line in the log.
    Silent,
    /// It keeps no queues: not asked again in this run.
    Lacks,
}

#[derive(Clone, Copy, PartialEq)]
enum Aim {
    Look,
    Save,
}

/// One talk with the server, with all it needs.
struct Job {
    aim: Aim,
    library: Library,
    state: State,
    kept: Kept,
    device: String,
}

/// How it ended.
enum Done {
    /// The queue of another device, and the server's time of it; nothing was saved.
    Offered(Aim, Box<Kept>, i64),
    /// Nothing to list; the server's time of what need not be looked at again.
    Looked(Option<i64>),
    /// The server's time of the save, if nobody else saved right after.
    Saved(Option<i64>, Stamp),
    Failed(Error),
}

impl Job {
    fn run(self) -> Done {
        self.talk().unwrap_or_else(Done::Failed)
    }

    fn talk(&self) -> Result<Done, Error> {
        let found = self.library.server_queue()?;
        let skip = match serverqueue::news(&self.state, found, &self.kept, &self.device) {
            News::Offer(kept, at) => return Ok(Done::Offered(self.aim, kept, at)),
            News::Skip(at) => Some(at),
            News::Nothing => None,
        };
        if self.aim == Aim::Look {
            return Ok(Done::Looked(skip));
        }

        let stamp = Stamp::of(&self.kept);
        self.library.save_server_queue(
            &stamp.ids,
            stamp.current.as_deref(),
            self.kept.position_s,
            &self.device,
        )?;
        let after = self.library.server_queue()?;
        let at = after.and_then(|queue| serverqueue::own_time(&queue, &self.device));

        Ok(Done::Saved(at, stamp))
    }
}

impl Sync {
    /// For the queue kept in `file`, which is `kept` now. Looks at the server at once.
    fn open(file: &Path, queue: Arc<Queue>, kept: &Kept, device: String) -> Sync {
        let state_file = file.with_file_name(STATE_FILE);
        let mut state = keep::read_state(&state_file);
        // Before the first run with a server's queue the file tells when it last changed.
        if state.changed == 0 {
            state.changed = written_ms(file);
        }
        let sound = heard(&queue, Sound::On);
        Sync {
            file: state_file,
            since: state.changed,
            state,
            device,
            queue,
            sound,
            mark: Mark::of(kept, sound),
            sent: Stamp::of(kept),
            pending: false,
            look_due: true,
            looked: None,
            saved: None,
            job: None,
            server: Server::Answers,
        }
    }

    /// Takes in how the queue stands; `kept` is only asked for where something may differ.
    fn note(&mut self, queue: Arc<Queue>, engine: Sound, kept: impl FnOnce() -> Kept) {
        let sound = heard(&queue, engine);
        if Arc::ptr_eq(&self.queue, &queue) && self.sound == sound {
            return;
        }
        let mark = Mark::of(&kept(), sound);
        if mark.moved(&self.mark) {
            self.pending = true;
            self.state.changed = clock_now() * 1000;
            keep::write_state(&self.file, &self.state);
        }
        (self.queue, self.sound, self.mark) = (queue, sound, mark);
    }

    /// A window came: time to look again, unless just done.
    fn look(&mut self, now: Instant) {
        self.look_due |= serverqueue::due(self.looked, LOOK_EVERY, now);
    }

    /// The talk that is due, if none is on.
    fn next(
        &mut self,
        now: Instant,
        library: &Library,
        kept: impl FnOnce() -> Kept,
    ) -> Option<Job> {
        if self.job.is_some() || self.server == Server::Lacks {
            return None;
        }
        let save = self.pending && serverqueue::due(self.saved, SAVE_EVERY, now);
        if self.look_due {
            (self.look_due, self.looked) = (false, Some(now));
            return Some(self.job_for(Aim::Look, library, kept()));
        }
        if !save {
            return None;
        }
        self.pending = false;
        let kept = kept();
        // An empty queue never wipes the server's.
        if kept.songs.is_empty() {
            return None;
        }
        self.saved = Some(now);
        Some(self.job_for(Aim::Save, library, kept))
    }

    fn job_for(&self, aim: Aim, library: &Library, kept: Kept) -> Job {
        let state = State {
            changed: self.since,
            ..self.state.clone()
        };
        Job {
            aim,
            library: library.clone(),
            state,
            kept,
            device: self.device.clone(),
        }
    }

    /// Takes in how a talk ended; a queue offered comes back to be listed.
    fn done(&mut self, done: Done) -> Option<(Box<Kept>, i64)> {
        self.job = None;
        match done {
            Done::Failed(why) => self.failed(&why),
            Done::Offered(aim, kept, at) => {
                self.server = Server::Answers;
                self.pending |= aim == Aim::Save;
                return Some((kept, at));
            }
            Done::Looked(skip) => {
                self.server = Server::Answers;
                if let Some(at) = skip {
                    self.seen(at);
                }
            }
            Done::Saved(at, stamp) => {
                self.server = Server::Answers;
                self.sent = stamp;
                self.state.saved = at.or(self.state.saved);
                keep::write_state(&self.file, &self.state);
            }
        }
        None
    }

    fn seen(&mut self, at: i64) {
        self.state.seen = Some(at);
        keep::write_state(&self.file, &self.state);
    }

    /// Everything goes on here: one line in the log, nothing for the person.
    fn failed(&mut self, why: &Error) {
        if self.server == Server::Answers {
            log::warn!("queue on the server: {why}");
        }
        self.server = match why {
            Error::NotFound => Server::Lacks,
            _ => Server::Silent,
        };
        self.pending = false;
    }

    /// Whether closing has something to save: also after a failed try, the last chance.
    fn unsent(&self, kept: &Kept) -> bool {
        let differs = self.pending || Stamp::of(kept) != self.sent;
        differs && !kept.songs.is_empty() && self.server != Server::Lacks
    }
}

/// A stopped queue waits, however the engine stands.
fn heard(queue: &Queue, engine: Sound) -> Sound {
    match queue.waits() {
        Some(_) => Sound::Off,
        None => engine,
    }
}

fn written_ms(file: &Path) -> i64 {
    let written = std::fs::metadata(file).and_then(|meta| meta.modified());
    let since = written
        .ok()
        .and_then(|at: SystemTime| at.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| since.as_millis() as i64)
}

impl Runner {
    /// From now on the queue kept in `file` is also the server's business.
    pub(super) fn open_sync(&mut self, file: &Path) {
        let kept = self.core.kept();
        let device = serverqueue::device();
        self.sync = Some(Sync::open(file, self.core.queue(), &kept, device));
    }

    pub(super) fn look_at_server(&mut self) {
        if let Some(sync) = &mut self.sync {
            sync.look(Instant::now());
        }
    }

    /// At each tick: what ended is taken in, what is due begins.
    pub(super) fn sync_tick(&mut self, engine: Sound) {
        let Some(sync) = &mut self.sync else {
            return;
        };
        sync.note(self.core.queue(), engine, || self.core.kept());
        if let Some(Ok(done)) = sync.job.as_ref().map(Receiver::try_recv) {
            self.synced(done);
        }

        let Some(sync) = &mut self.sync else {
            return;
        };
        let now = Instant::now();
        let Some(job) = sync.next(now, &self.parts.library, || self.core.kept()) else {
            return;
        };
        let (done, wait) = crossbeam_channel::bounded(1);
        sync.job = Some(wait);
        self.pool.run(move || {
            let _ = done.send(job.run());
        });
    }

    /// A queue offered is listed and written before it counts as seen.
    fn synced(&mut self, done: Done) {
        let Some((kept, at)) = self.sync.as_mut().and_then(|sync| sync.done(done)) else {
            return;
        };
        self.step(Input::FromServer(*kept));
        if let Some(keeper) = &mut self.keeper {
            keeper.write_begun(self.core.begun());
        }
        if let Some(sync) = &mut self.sync {
            sync.seen(at);
        }
    }

    /// The last save as the player closes: waits for a talk under way and then for its
    /// own, `QUIT_WAIT` in all. A thread of its own: the pool may be busy downloading.
    pub(super) fn close_sync(&mut self) {
        let end = Instant::now() + QUIT_WAIT;
        loop {
            let kept = self.core.kept();
            let Some(sync) = &mut self.sync else {
                return;
            };
            if sync.job.is_none() {
                if !sync.unsent(&kept) {
                    return;
                }
                sync.pending = false;
                let job = sync.job_for(Aim::Save, &self.parts.library, kept);
                let (done, wait) = crossbeam_channel::bounded(1);
                sync.job = Some(wait);
                std::thread::spawn(move || {
                    let _ = done.send(job.run());
                });
            }
            let Some(Ok(done)) = sync.job.as_ref().map(|job| job.recv_deadline(end)) else {
                return;
            };
            let failed = matches!(done, Done::Failed(_));
            self.synced(done);
            // One try at the end: a server that fails is not asked again.
            if failed {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
