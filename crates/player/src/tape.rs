//! The tape: what an internet radio sent, held in the cache while the station is on, so it
//! can be paused and wound back.
//!
//! ```text
//!  reception ─ connect, append ─▶ [ base ………… connection 1 )[ connection 2 …… end ]
//!                                   ▲ the oldest held          ▲
//!                                 marks: second ↔ byte        play(cursor) ─▶ reader
//! ```
//! Its seconds are those of arrival. What a connection sends at once as it opens is one
//! instant, and the time without a connection is not on the tape. The bytes lie in files
//! without a name (gone with the tape, also after a crash). Where no file can be written
//! only the newest bytes stay, in memory, and nothing is held for winding back.

use std::collections::VecDeque;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use header::{Head, Join, Scan, next_page};

mod header;
#[cfg(test)]
mod tests;

/// The folder of the tapes in the cache.
const FOLDER: &str = "radio-tape";
/// What arrives so soon after connecting counts as that instant.
const BURST: Duration = Duration::from_secs(1);
/// A second of the tape gets a byte position this often.
const MARK_STEP_S: f64 = 0.25;
/// A reader of the live sound begins this far before the end: enough for a decoder to open.
const LIVE_STOCK: u64 = 64 * 1024;
/// How far the next Ogg page is looked for.
const PAGE_SEARCH: usize = 128 * 1024;

/// How much a tape holds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    span: Duration,
    bytes: u64,
    /// The bytes of one file.
    segment: u64,
    /// The bytes kept where no file can be written.
    memory: u64,
    /// The memory for headers: a station may send hardly anything else.
    heads: u64,
}

impl Limits {
    pub(crate) const KEPT: Limits = Limits {
        span: Duration::from_secs(2 * 60 * 60),
        bytes: 1024 * 1024 * 1024,
        segment: 16 * 1024 * 1024,
        memory: 1024 * 1024,
        heads: 8 * 1024 * 1024,
    };
}

/// For how long a reception ends while its tape stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Gone {
    /// It is asked for again.
    ForNow,
    /// The tape is complete: its reader ends the stream there.
    ForGood,
}

/// Where a reader begins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum TapeSpot {
    /// At this second of the tape.
    At(f64),
    Live,
    /// With what arrives from now on.
    Next,
}

/// A reader's place on the tape.
#[derive(Debug)]
pub(crate) struct Cursor {
    spot: TapeSpot,
    at: Option<u64>,
    /// The start of the connection announced.
    connection: Option<u64>,
}

impl Cursor {
    pub(crate) fn new(spot: TapeSpot) -> Cursor {
        Cursor {
            spot,
            at: None,
            connection: None,
        }
    }
}

/// What a reader does next.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    /// A connection begins for it: `head` goes before its bytes.
    Connect {
        content_type: String,
        head: Arc<Vec<u8>>,
    },
    /// So many bytes are in the buffer.
    Bytes(usize),
    /// Nothing more yet.
    Wait,
    /// The connection broke off and all of it is read.
    Cut,
    /// The tape is closed and played to its end.
    Over,
}

#[derive(Debug, Clone, Copy)]
struct Mark {
    second: f64,
    at: u64,
}

#[derive(Debug)]
struct Connection {
    start: u64,
    content_type: String,
    heads: Vec<Head>,
    scan: Scan,
    /// The second of the tape it began at, and when that was.
    second: f64,
    since: Duration,
    /// Nothing more of it will come.
    broken: bool,
}

/// Where the bytes lie.
#[derive(Debug)]
enum Store {
    /// Files of `Limits::segment` bytes; `first` is the number of the first one held.
    Disk {
        folder: PathBuf,
        files: VecDeque<File>,
        first: u64,
    },
    Memory(VecDeque<u8>),
}

/// Offsets count every byte ever appended.
#[derive(Debug)]
pub(crate) struct Tape {
    store: Store,
    limits: Limits,
    base: u64,
    end: u64,
    edge_s: f64,
    marks: VecDeque<Mark>,
    connections: VecDeque<Connection>,
    /// Nothing more will be appended.
    closed: bool,
}

impl Tape {
    /// A tape in the cache folder `cache`; without one it holds nothing for winding back.
    pub(crate) fn new(cache: Option<&Path>, limits: Limits) -> Tape {
        let folder = cache.map(|cache| cache.join(FOLDER));
        let made = folder.and_then(|folder| {
            let made = DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&folder);
            match made {
                Ok(()) => Some(folder),
                Err(why) => {
                    log::warn!("radio tape: {why}");
                    None
                }
            }
        });
        let store = match made {
            Some(folder) => Store::Disk {
                folder,
                files: VecDeque::new(),
                first: 0,
            },
            None => Store::Memory(VecDeque::new()),
        };

        Tape {
            store,
            limits,
            base: 0,
            end: 0,
            edge_s: 0.0,
            marks: VecDeque::new(),
            connections: VecDeque::new(),
            closed: false,
        }
    }

    /// A connection stands: the bytes from now on are a stream of its own.
    pub(crate) fn connect(&mut self, content_type: &str, now: Duration) {
        // Nothing came of the one before.
        let end = self.end;
        if self
            .connections
            .back()
            .is_some_and(|last| last.start == end)
        {
            self.connections.pop_back();
        }
        self.connections.push_back(Connection {
            start: end,
            content_type: content_type.to_string(),
            heads: Vec::new(),
            scan: Scan::new(),
            second: self.edge_s,
            since: now,
            broken: false,
        });
    }

    /// The connection is lost or left: what is there of it is all.
    pub(crate) fn cut(&mut self) {
        if let Some(connection) = self.connections.back_mut() {
            connection.broken = true;
        }
    }

    /// The station is gone: what is there is all.
    pub(crate) fn close(&mut self) {
        self.closed = true;
    }

    /// The next bytes of the connection, arrived at `now`.
    pub(crate) fn append(&mut self, bytes: &[u8], now: Duration) {
        let Some(connection) = self.connections.back_mut() else {
            return;
        };
        let late = now.saturating_sub(connection.since).saturating_sub(BURST);
        let second = (connection.second + late.as_secs_f64()).max(self.edge_s);
        let heads = connection.scan.feed(connection.start, bytes);
        connection.heads.extend(heads);

        let begins = connection.start == self.end;
        let due = |mark: &Mark| second - mark.second >= MARK_STEP_S;
        if begins || self.marks.back().is_none_or(due) {
            self.marks.push_back(Mark {
                second,
                at: self.end,
            });
        }
        self.edge_s = second;

        self.write(bytes);
        self.end += bytes.len() as u64;
        self.trim();
    }

    /// The first and last second held for winding back; none where nothing is.
    pub(crate) fn held(&self) -> Option<(f64, f64)> {
        let first = self.marks.front()?;
        matches!(self.store, Store::Disk { .. }).then_some((first.second, self.edge_s))
    }

    /// Writes `bytes` at the end; a disk that takes no more leaves the tape to memory.
    fn write(&mut self, bytes: &[u8]) {
        let segment = self.limits.segment;
        let written = match &mut self.store {
            Store::Disk {
                folder,
                files,
                first,
            } => write_files(folder, files, *first, segment, self.end, bytes),
            Store::Memory(kept) => {
                kept.extend(bytes);
                return;
            }
        };
        if let Err(why) = written {
            log::warn!("radio tape: {why}; no winding back");
            self.base = self.end;
            self.store = Store::Memory(bytes.iter().copied().collect());
        }
    }

    /// Drops what is too old or too much.
    fn trim(&mut self) {
        let span = self.limits.span.as_secs_f64();
        let most = match self.store {
            Store::Disk { .. } => self.limits.bytes,
            Store::Memory(_) => self.limits.memory,
        };
        let least = self.end.saturating_sub(most);
        let least = least.max(self.base).max(self.heads_from());
        while self.marks.len() > 1
            && (self.edge_s - self.marks[1].second >= span || self.marks[0].at < least)
        {
            self.marks.pop_front();
        }
        let Some(first) = self.marks.front_mut() else {
            return;
        };
        first.at = first.at.max(least);
        let base = first.at;

        self.forget(base);
    }

    /// The place of the oldest head there is memory for; 0 while all fit. Before it nothing
    /// can be joined, so nothing is held.
    fn heads_from(&self) -> u64 {
        let heads = || self.connections.iter().flat_map(|one| &one.heads);
        let mut size: u64 = heads().map(Head::cost).sum();
        let mut from = 0;
        for (head, next) in heads().zip(heads().skip(1)) {
            if size <= self.limits.heads {
                break;
            }
            size -= head.cost();
            from = next.at;
        }

        from
    }

    /// Lets go of the bytes, connections and heads before `base`.
    fn forget(&mut self, base: u64) {
        match &mut self.store {
            Store::Disk { files, first, .. } => {
                while !files.is_empty() && (*first + 1) * self.limits.segment <= base {
                    files.pop_front();
                    *first += 1;
                }
            }
            Store::Memory(kept) => {
                let gone = (base - self.base).min(kept.len() as u64);
                kept.drain(..gone as usize);
            }
        }
        self.base = base;

        while self.connections.len() > 1 && self.connections[1].start <= base {
            self.connections.pop_front();
        }
        if let Some(connection) = self.connections.front_mut() {
            let passed = connection.heads.iter().filter(|head| head.at <= base);
            let spare = passed.count().saturating_sub(1);
            connection.heads.drain(..spare);
        }
    }

    /// What the reader at `cursor` does next; bytes go into `buf`.
    pub(crate) fn play(&self, cursor: &mut Cursor, buf: &mut [u8]) -> Step {
        let at = *cursor.at.get_or_insert_with(|| self.offset(cursor.spot));
        // Dropped under the reader: it goes on with the oldest.
        if at < self.base {
            cursor.at = Some(self.base);
            cursor.connection = None;
            return self.play(cursor, buf);
        }
        // Before a connection is announced: one without a byte yet is not.
        if at >= self.end {
            let broken = self.connections.back().is_some_and(|last| last.broken);
            return match (self.closed, broken) {
                (true, _) => Step::Over,
                (false, true) => Step::Cut,
                (false, false) => Step::Wait,
            };
        }
        let Some(index) = self.connections.iter().rposition(|c| c.start <= at) else {
            return Step::Wait;
        };
        let connection = &self.connections[index];
        if cursor.connection != Some(connection.start) {
            let (at, head) = self.join(connection, at);
            cursor.connection = Some(connection.start);
            cursor.at = Some(at);
            return Step::Connect {
                content_type: connection.content_type.clone(),
                head,
            };
        }

        let next = self.connections.get(index + 1);
        let end = next.map_or(self.end, |next| next.start);
        let most = buf.len().min(end.saturating_sub(at) as usize);
        let count = self.read(at, &mut buf[..most]);
        if count == 0 {
            return Step::Wait;
        }
        cursor.at = Some(at + count as u64);
        Step::Bytes(count)
    }

    fn offset(&self, spot: TapeSpot) -> u64 {
        let second = match spot {
            TapeSpot::At(second) => second,
            TapeSpot::Next => return self.end,
            TapeSpot::Live => {
                let newest = self.connections.back().map_or(0, |newest| newest.start);
                return self
                    .end
                    .saturating_sub(LIVE_STOCK)
                    .max(newest)
                    .max(self.base);
            }
        };
        // The first byte of that second, else the last one marked before it.
        let after = self.marks.partition_point(|mark| mark.second < second);
        let exact = self
            .marks
            .get(after)
            .is_some_and(|mark| mark.second <= second);
        let index = if exact {
            after
        } else {
            after.saturating_sub(1)
        };
        self.marks.get(index).map_or(self.base, |mark| mark.at)
    }

    /// Where a reader joins `connection` at `at`, and what it needs before.
    fn join(&self, connection: &Connection, at: u64) -> (u64, Arc<Vec<u8>>) {
        let head = connection.heads.iter().rfind(|head| head.at <= at);
        let Some(head) = head.filter(|_| at > connection.start) else {
            return (at, Arc::default());
        };
        let at = at.max(head.end());
        let into = at - head.end();
        let at = match head.join {
            Join::Page => at + self.to_page(at) as u64,
            Join::Frame(frame) => at + (frame - into % frame) % frame,
            Join::Anywhere => at,
        };
        (at, head.bytes.clone())
    }

    /// The bytes from `at` to the next Ogg page; 0 while none is there.
    fn to_page(&self, at: u64) -> usize {
        let mut buf = vec![0; PAGE_SEARCH];
        let mut count = 0;
        while count < buf.len() {
            let more = self.read(at + count as u64, &mut buf[count..]);
            if more == 0 {
                break;
            }
            count += more;
        }
        next_page(&buf[..count]).unwrap_or(0)
    }

    /// Bytes from `at` on; fewer than asked at the end of a file.
    fn read(&self, at: u64, buf: &mut [u8]) -> usize {
        let most = buf.len().min(self.end.saturating_sub(at) as usize);
        match &self.store {
            Store::Disk { files, first, .. } => {
                let segment = self.limits.segment;
                let Some(file) = files.get((at / segment - first) as usize) else {
                    return 0;
                };
                let within = at % segment;
                let most = most.min((segment - within) as usize);
                file.read_at(&mut buf[..most], within).unwrap_or(0)
            }
            Store::Memory(kept) => {
                let from = (at - self.base) as usize;
                for (to, byte) in buf[..most].iter_mut().zip(kept.range(from..)) {
                    *to = *byte;
                }
                most
            }
        }
    }
}

/// Writes `bytes`, which begin at offset `at`, into the files, making new ones as needed.
fn write_files(
    folder: &Path,
    files: &mut VecDeque<File>,
    first: u64,
    segment: u64,
    mut at: u64,
    mut bytes: &[u8],
) -> io::Result<()> {
    while !bytes.is_empty() {
        let index = (at / segment - first) as usize;
        while files.len() <= index {
            files.push_back(nameless(folder)?);
        }
        let within = at % segment;
        let count = bytes.len().min((segment - within) as usize);
        files[index].write_all_at(&bytes[..count], within)?;
        at += count as u64;
        bytes = &bytes[count..];
    }
    Ok(())
}

/// A new file for the owner alone, without a name: gone once closed.
fn nameless(folder: &Path) -> io::Result<File> {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    let path = folder.join(format!("{}-{made}", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;

    Ok(file)
}
