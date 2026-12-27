//! Reservations of cards another program still has open (one that asks for no reservation,
//! such as `aplay -D hw:`). Given back while the card is busy, the sound server looks at it,
//! finds no output and keeps it that way, for every program, also once the card is free.
//!
//! ```text
//!  hand_back ─▶ card busy ─▶ a thread holds Audio<n> ─▶ free, or asked for higher: given up
//!                                      │
//!  the same card asked alone anew ◀────┘ takes it along
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};

use crate::reserve::Reserved;

/// How often a held card is looked at. Under the second a request for it is waited with.
const LOOK: Duration = Duration::from_millis(500);
/// What `status` says of a stream nobody has open.
const CLOSED: &str = "closed";

/// The one owner of reservations that outlive their output; dropped, it lets go of all.
pub(crate) struct Lingering {
    asound: PathBuf,
    waiting: Vec<Waiting>,
}

/// A reservation and the thread that has it.
struct Waiting {
    card: u32,
    take: Sender<()>,
    /// Ends with the reservation if it was taken from it, else with it given up.
    thread: JoinHandle<Option<Reserved>>,
}

impl Default for Lingering {
    fn default() -> Self {
        Lingering::over(super::exclusive::ASOUND.into())
    }
}

impl Lingering {
    /// `asound` is `/proc/asound`.
    pub(crate) fn over(asound: PathBuf) -> Lingering {
        Lingering {
            asound,
            waiting: Vec::new(),
        }
    }

    pub(super) fn busy(&self, card: u32) -> bool {
        !is_free(&self.asound, card)
    }

    /// Holds `reserved` until its card is free or another asks for it.
    pub(super) fn keep(&mut self, reserved: Reserved) {
        self.waiting.retain(|waiting| !waiting.thread.is_finished());
        let card = reserved.card();
        let asound = self.asound.clone();
        let (take, taken) = crossbeam_channel::bounded(1);
        // Without a thread the closure is dropped, and the card given back at once.
        let spawned = std::thread::Builder::new()
            .name("klang-linger".into())
            .spawn(move || hold(reserved, &asound, &taken));
        match spawned {
            Ok(thread) => self.waiting.push(Waiting { card, take, thread }),
            Err(why) => log::warn!("holding the sound card: {why}"),
        }
    }

    /// The reservation of `card`, if it is still held and nobody waits for it.
    pub(super) fn take(&mut self, card: u32) -> Option<Reserved> {
        let at = self
            .waiting
            .iter()
            .position(|waiting| waiting.card == card)?;
        let waiting = self.waiting.swap_remove(at);
        // Fails once the thread has ended.
        let _ = waiting.take.send(());
        let reserved = waiting.thread.join().ok().flatten();
        reserved.filter(|reserved| !reserved.asked_back())
    }
}

impl Drop for Lingering {
    fn drop(&mut self) {
        for Waiting { take, thread, .. } in self.waiting.drain(..) {
            drop(take);
            let _ = thread.join();
        }
    }
}

/// Returns `reserved` when taken, else drops it: once free, asked for, or let go.
fn hold(reserved: Reserved, asound: &Path, taken: &Receiver<()>) -> Option<Reserved> {
    while !reserved.asked_back() && !is_free(asound, reserved.card()) {
        match taken.recv_timeout(LOOK) {
            Ok(()) => return Some(reserved),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    None
}

/// Whether no playback stream of `card` is open; a card that is gone has none.
fn is_free(asound: &Path, card: u32) -> bool {
    let playback = |name: &str| name.starts_with("pcm") && name.ends_with('p');
    !entries(&asound.join(format!("card{card}")), playback)
        .into_iter()
        .flat_map(|pcm| entries(&pcm, |name| name.starts_with("sub")))
        .filter_map(|sub| fs::read_to_string(sub.join("status")).ok())
        .any(|status| status.trim() != CLOSED)
}

/// The entries of `dir` whose name is `wanted`; none where it cannot be read.
fn entries(dir: &Path, wanted: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let all = fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter(|entry| entry.file_name().to_str().is_some_and(&wanted))
        .map(|entry| entry.path())
        .collect()
}

#[cfg(test)]
mod tests;
