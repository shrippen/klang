//! A file that is still being written, e.g. a download: the writer says how far it got,
//! the decoder only reads what is there.
//!
//! ```text
//!  writer ──grew(bytes) / done() / failed(why)──▶ Growing ◀── decoder: written(), state()
//! ```
//! Atomics only; the failure text sits behind a lock that only the decode side takes.

use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use symphonia::core::io::MediaSource;

/// Bytes that must be there before the file is opened.
const OPEN_BYTES: u64 = 256 * 1024;
/// Bytes that must lie unread before the next packet is decoded.
const AHEAD_BYTES: u64 = 1024 * 1024;
/// Bytes that must lie unread for the packet decoded at opening: more than symphonia reads
/// at once (32 KiB) and an access unit (6 KiB at most).
const FIRST_BYTES: u64 = 64 * 1024;

// A state of 0 (the default) is growing.
const DONE: u8 = 1;
const FAILED: u8 = 2;

/// Where a growing file stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Growing,
    Done,
    Failed,
}

#[derive(Debug, Default)]
struct Inner {
    written: AtomicU64,
    /// What was written when opening last failed: the next try waits for more.
    missed: AtomicU64,
    state: AtomicU8,
    why: Mutex<Option<String>>,
}

/// A cheap handle to a file still being written; clones share it.
#[derive(Debug, Clone, Default)]
pub struct Growing(Arc<Inner>);

impl PartialEq for Growing {
    fn eq(&self, other: &Growing) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the decoder may do next.
pub(crate) enum Gate {
    Wait,
    Go,
    Failed(String),
}

impl Growing {
    pub fn new() -> Growing {
        Growing::default()
    }

    /// `total_bytes` of the file are written (and flushed) so far.
    pub fn grew(&self, total_bytes: u64) {
        self.0.written.fetch_max(total_bytes, Ordering::Release);
    }

    /// The file is complete.
    pub fn done(&self) {
        self.0.state.store(DONE, Ordering::Release);
    }

    /// The file will never be complete.
    pub fn failed(&self, why: impl Into<String>) {
        if let Ok(mut slot) = self.0.why.lock() {
            *slot = Some(why.into());
        }
        self.0.state.store(FAILED, Ordering::Release);
    }

    pub fn written(&self) -> u64 {
        self.0.written.load(Ordering::Acquire)
    }

    pub fn state(&self) -> State {
        match self.0.state.load(Ordering::Acquire) {
            DONE => State::Done,
            FAILED => State::Failed,
            _ => State::Growing,
        }
    }

    /// Opening failed with what is written now: wait for more.
    pub(crate) fn missed_open(&self) {
        self.0.missed.store(self.written(), Ordering::Release);
    }

    fn why(&self) -> String {
        let slot = self.0.why.lock().ok().and_then(|slot| slot.clone());
        slot.unwrap_or_else(|| "the download failed".into())
    }

    /// Whether the file may be opened to start `start_s` seconds in: a seek needs it all.
    pub(crate) fn before_open(&self, start_s: f64) -> Gate {
        match self.state() {
            State::Failed => Gate::Failed(self.why()),
            State::Done => Gate::Go,
            State::Growing if start_s > 0.0 || self.written() < OPEN_BYTES => Gate::Wait,
            // Every probe reads all that is written: none again before more came.
            State::Growing if self.written() <= self.0.missed.load(Ordering::Acquire) => Gate::Wait,
            State::Growing => Gate::Go,
        }
    }

    /// Whether the packet decoded at opening may be read without reaching the end of what
    /// is written.
    pub(crate) fn before_first_packet(&self, read: u64) -> Gate {
        match self.state() {
            State::Growing if self.written().saturating_sub(read) < FIRST_BYTES => Gate::Wait,
            State::Growing | State::Done => Gate::Go,
            State::Failed => Gate::Failed(self.why()),
        }
    }

    /// Whether the next packet may be decoded, `read` bytes of the file being consumed.
    pub(crate) fn before_packet(&self, read: u64) -> Gate {
        match self.state() {
            State::Failed => Gate::Failed(self.why()),
            State::Done => Gate::Go,
            State::Growing if self.written().saturating_sub(read) < AHEAD_BYTES => Gate::Wait,
            State::Growing => Gate::Go,
        }
    }
}

/// The file as symphonia reads it: counts the bytes read; while growing, its end is unknown
/// and it cannot seek.
pub(crate) struct Tracked {
    file: std::fs::File,
    read: Arc<AtomicU64>,
    growing: Option<Growing>,
}

impl Tracked {
    pub(crate) fn new(
        file: std::fs::File,
        read: Arc<AtomicU64>,
        growing: Option<Growing>,
    ) -> Tracked {
        Tracked {
            file,
            read,
            growing,
        }
    }

    /// Whether the file is still being written.
    fn open_ended(&self) -> bool {
        self.growing
            .as_ref()
            .is_some_and(|growing| growing.state() != State::Done)
    }
}

impl Read for Tracked {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let count = self.file.read(buf)?;
        self.read.fetch_add(count as u64, Ordering::Release);
        Ok(count)
    }
}

impl Seek for Tracked {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let at = self.file.seek(to)?;
        self.read.store(at, Ordering::Release);
        Ok(at)
    }
}

impl MediaSource for Tracked {
    fn is_seekable(&self) -> bool {
        !self.open_ended()
    }

    fn byte_len(&self) -> Option<u64> {
        if self.open_ended() {
            return None;
        }
        self.file.metadata().ok().map(|meta| meta.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opens(growing: &Growing) -> bool {
        matches!(growing.before_open(0.0), Gate::Go)
    }

    /// A header longer than what is there is probed again only once more came.
    #[test]
    fn a_missed_open_waits_for_more_bytes() {
        let growing = Growing::new();
        growing.grew(OPEN_BYTES);
        assert!(opens(&growing));

        growing.missed_open();
        assert!(!opens(&growing), "probed again without new bytes");
        growing.grew(OPEN_BYTES + 1);
        assert!(opens(&growing));
    }
}
