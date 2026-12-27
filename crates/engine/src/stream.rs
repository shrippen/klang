//! A source without end, e.g. a radio station: whoever fills it pushes bytes, the decode
//! side reads them out of a bounded buffer in memory.
//!
//! ```text
//!  filler ──connect(type) / push(bytes) / ended() / failed(why)──▶ Stream ◀── decoder
//!
//!  buffer: [ read, kept for a deck opened anew │ unread ]  ≤ 1 MiB
//!          ▲ base                              ▲ cursor    a full one drops its oldest
//!  connections: [ first ........ )[ second ...... )         each has its own header
//! ```
//! A full buffer drops the oldest bytes instead of holding up the filler: a station sends
//! in real time, and one held up would cut the connection. It only fills while nothing
//! plays it (paused), and then the newest is what is wanted; decoders find the next frame
//! or page by themselves.
//!
//! Only the filler and the decode side take the lock, never the render thread.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSource;

use crate::growing::Gate;

/// Bytes kept at most: 65 s at 128 kbit/s.
const CAPACITY: usize = 1024 * 1024;
/// Unread bytes before a connection is opened, or played again after it ran dry: 2 s at
/// 128 kbit/s.
const STOCK: u64 = 32 * 1024;
/// Below this many unread bytes it is dry: more than one packet or page takes.
const LOW: u64 = 16 * 1024;
/// A connection that does not open with this much is no audio klang knows.
const HOPELESS: u64 = 512 * 1024;
/// How often a read waiting for bytes looks whether its deck is gone.
const NAP: Duration = Duration::from_millis(50);

/// The bytes of one connection, from `start` to the next one's.
#[derive(Debug, Default)]
struct Connection {
    start: u64,
    content_type: String,
}

#[derive(Debug)]
enum Over {
    Ended,
    Failed(String),
}

/// Offsets count every byte ever pushed.
#[derive(Debug)]
struct Inner {
    bytes: VecDeque<u8>,
    /// The offset of the first byte kept.
    base: u64,
    /// The next byte to read.
    cursor: u64,
    /// Never empty; the first one holds the cursor once a reader was made.
    connections: VecDeque<Connection>,
    /// Which reader may read: the newest.
    reader: u64,
    /// What was written when opening last failed: the next try waits for more.
    missed: u64,
    over: Option<Over>,
}

impl Inner {
    fn written(&self) -> u64 {
        self.base + self.bytes.len() as u64
    }

    /// Where the connection that starts at `start` ends; none while it is the newest.
    fn end_of(&self, start: u64) -> Option<u64> {
        self.connections
            .iter()
            .map(|connection| connection.start)
            .find(|&next| next > start)
    }

    /// Whether no byte will follow those of the connection at `start`.
    fn closed(&self, start: u64) -> bool {
        self.over.is_some() || self.end_of(start).is_some()
    }

    fn unread(&self, start: u64) -> u64 {
        let end = self.end_of(start).unwrap_or(self.written());
        end.saturating_sub(self.cursor.max(self.base))
    }

    /// Forgets the connections the cursor has left.
    fn move_on(&mut self) {
        self.cursor = self.cursor.max(self.base);
        while self.connections.len() > 1 && self.connections[1].start <= self.cursor {
            self.connections.pop_front();
        }
    }
}

#[derive(Debug)]
struct Shared {
    inner: Mutex<Inner>,
    more: Condvar,
    /// Something of it was played: a deck opened from now on goes on, not back.
    heard: AtomicBool,
}

/// A cheap handle to a stream; clones share it.
#[derive(Debug, Clone)]
pub struct Stream(Arc<Shared>);

impl PartialEq for Stream {
    fn eq(&self, other: &Stream) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for Stream {
    fn default() -> Stream {
        let inner = Inner {
            bytes: VecDeque::new(),
            base: 0,
            cursor: 0,
            connections: VecDeque::from([Connection::default()]),
            reader: 0,
            missed: 0,
            over: None,
        };
        Stream(Arc::new(Shared {
            inner: Mutex::new(inner),
            more: Condvar::new(),
            heard: AtomicBool::new(false),
        }))
    }
}

/// Where a deck's decoder begins to read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum From {
    /// A new deck: at the newest connection's first byte, while nothing was heard.
    Start,
    /// The same deck after a connection: where the one before stopped.
    Here,
}

/// What a read does when nothing is there.
#[derive(Clone)]
pub(crate) enum Dry {
    /// It reports the end at once: decoding inside the mixer core.
    Report,
    /// It waits for more until the flag says its deck is gone.
    Wait(Arc<dyn Fn() -> bool + Send + Sync>),
}

/// Whether a connection can be opened now.
pub(crate) enum Opening {
    Wait,
    Go(Reader),
    /// Ended and all of it read.
    Over,
    Failed(String),
}

/// What follows a connection that gave all it had.
#[derive(Debug, PartialEq)]
pub(crate) enum After {
    More,
    Nothing,
}

impl Stream {
    pub fn new() -> Stream {
        Stream::default()
    }

    /// A new connection: the bytes pushed from now on begin a stream of their own, of the
    /// MIME type `content_type` (empty: unknown).
    pub fn connect(&self, content_type: &str) {
        let mut inner = self.lock();
        let start = inner.written();
        let content_type = content_type.to_string();
        match inner.connections.back_mut() {
            // Nothing came of the one before.
            Some(last) if last.start == start => last.content_type = content_type,
            _ => inner.connections.push_back(Connection {
                start,
                content_type,
            }),
        }
        drop(inner);
        self.0.more.notify_all();
    }

    /// The next bytes of the connection. Never waits: a full buffer drops its oldest.
    pub fn push(&self, bytes: &[u8]) {
        let mut inner = self.lock();
        inner.bytes.extend(bytes);
        let excess = inner.bytes.len().saturating_sub(CAPACITY);
        inner.bytes.drain(..excess);
        inner.base += excess as u64;
        drop(inner);
        self.0.more.notify_all();
    }

    /// Nothing follows: what is there plays out.
    pub fn ended(&self) {
        self.finish(Over::Ended);
    }

    /// The source fails at once.
    pub fn failed(&self, why: impl Into<String>) {
        self.finish(Over::Failed(why.into()));
    }

    /// Something of it is heard. Safe on the render thread.
    pub(crate) fn heard(&self) {
        self.0.heard.store(true, Ordering::Release);
    }

    fn finish(&self, over: Over) {
        self.lock().over = Some(over);
        self.0.more.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A reader for the next decoder, once there is enough to open.
    pub(crate) fn open(&self, from: From, dry: Dry) -> Opening {
        let mut inner = self.lock();
        if let Some(Over::Failed(why)) = &inner.over {
            return Opening::Failed(why.clone());
        }
        if from == From::Start && !self.0.heard.load(Ordering::Acquire) {
            let newest = inner.connections.back().map_or(0, |newest| newest.start);
            inner.cursor = newest;
        }
        inner.move_on();

        let start = inner.connections[0].start;
        if inner.closed(start) {
            if inner.unread(start) == 0 {
                return Opening::Over;
            }
        } else if inner.unread(start) < STOCK || inner.written() <= inner.missed {
            return Opening::Wait;
        }
        inner.reader += 1;
        Opening::Go(Reader {
            at: inner.cursor,
            stream: self.clone(),
            id: inner.reader,
            start,
            dry,
            opened: Arc::default(),
        })
    }

    /// Opening `reader` failed with `why`: more may help, or the next connection.
    pub(crate) fn missed(&self, start: u64, at: u64, why: String) -> Opening {
        let mut inner = self.lock();
        if let Some(next) = inner.end_of(start) {
            inner.cursor = next;
            return Opening::Wait;
        }
        if inner.over.is_some() || inner.written().saturating_sub(start) >= HOPELESS {
            return Opening::Failed(why);
        }
        inner.missed = inner.written() + LOW;
        // What the try read is read again.
        inner.cursor = at;
        Opening::Wait
    }

    /// Whether the next packet of the connection at `start` may be decoded; `starved`
    /// holds from running dry until there is stock again.
    pub(crate) fn before_packet(&self, start: u64, starved: &mut bool) -> Gate {
        let inner = self.lock();
        if let Some(Over::Failed(why)) = &inner.over {
            return Gate::Failed(why.clone());
        }
        if inner.closed(start) {
            return Gate::Go;
        }
        let wanted = if *starved { STOCK } else { LOW };
        *starved = inner.unread(start) < wanted;
        if *starved { Gate::Wait } else { Gate::Go }
    }

    /// What follows the connection at `start`, which a decoder is through with.
    pub(crate) fn after(&self, start: u64) -> After {
        let inner = self.lock();
        match inner.over.is_some() && inner.end_of(start).is_none() {
            true => After::Nothing,
            false => After::More,
        }
    }
}

/// One connection as symphonia reads it: no length, no seek.
pub(crate) struct Reader {
    stream: Stream,
    id: u64,
    /// The offset its connection starts at.
    pub(crate) start: u64,
    /// Where it began to read.
    pub(crate) at: u64,
    dry: Dry,
    /// Set once the header is read: from then on an empty buffer is waited for, so that no
    /// packet is cut off.
    opened: Arc<AtomicBool>,
}

impl Reader {
    /// The connection's MIME type or, without a slash, file extension.
    pub(crate) fn hint(&self) -> Hint {
        let mut hint = Hint::new();
        let inner = self.stream.lock();
        let Some(connection) = inner.connections.iter().find(|c| c.start == self.start) else {
            return hint;
        };
        let kind = connection.content_type.as_str();
        if kind.contains('/') {
            hint.mime_type(kind);
        } else if !kind.is_empty() {
            hint.with_extension(kind);
        }
        hint
    }

    pub(crate) fn opened(&self) -> Arc<AtomicBool> {
        self.opened.clone()
    }

    fn may_wait(&self) -> bool {
        match &self.dry {
            Dry::Report => false,
            Dry::Wait(gone) => self.opened.load(Ordering::Acquire) && !gone(),
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut inner = self.stream.lock();
        loop {
            if inner.reader != self.id {
                return Err(std::io::Error::other("another deck reads the stream"));
            }
            inner.cursor = inner.cursor.max(inner.base);
            let count = (inner.unread(self.start).min(buf.len() as u64)) as usize;
            if count > 0 {
                let from = (inner.cursor - inner.base) as usize;
                for (to, byte) in buf.iter_mut().zip(inner.bytes.range(from..from + count)) {
                    *to = *byte;
                }
                inner.cursor += count as u64;
                return Ok(count);
            }
            if inner.closed(self.start) || !self.may_wait() {
                return Ok(0);
            }
            inner = self
                .stream
                .0
                .more
                .wait_timeout(inner, NAP)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Seek for Reader {
    fn seek(&mut self, _to: SeekFrom) -> std::io::Result<u64> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

impl MediaSource for Reader {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(reader: &mut Reader) -> Vec<u8> {
        let mut all = Vec::new();
        reader.read_to_end(&mut all).unwrap();
        all
    }

    fn open(stream: &Stream, from: From) -> Reader {
        match stream.open(from, Dry::Report) {
            Opening::Go(reader) => reader,
            _ => panic!("not opened"),
        }
    }

    /// The filler is never held up; what nobody read gives way.
    #[test]
    fn a_full_buffer_keeps_the_newest_bytes() {
        let stream = Stream::new();
        stream.push(&[1; CAPACITY]);
        stream.push(&[2; 100]);

        let all = read_all(&mut open(&stream, From::Start));

        assert_eq!(all.len(), CAPACITY);
        assert!(all.ends_with(&[2; 100]));
    }

    #[test]
    fn a_connection_ends_where_the_next_begins() {
        let stream = Stream::new();
        stream.push(&[1; 100]);
        let mut first = open_closed(&stream);
        assert_eq!(read_all(&mut first), vec![1; 100]);

        stream.push(&[2; 50]);
        stream.ended();
        assert_eq!(read_all(&mut open(&stream, From::Here)), vec![2; 50]);
        assert!(matches!(
            stream.open(From::Here, Dry::Report),
            Opening::Over
        ));
    }

    /// A reader on a stream whose first connection is over.
    fn open_closed(stream: &Stream) -> Reader {
        stream.heard();
        stream.connect("");
        open(stream, From::Here)
    }

    #[test]
    fn a_new_deck_reads_the_start_again_until_it_was_heard() {
        let stream = Stream::new();
        stream.push(&[1; STOCK as usize]);
        let mut buf = [0; 100];
        let mut first = open(&stream, From::Start);
        first.read_exact(&mut buf).unwrap();

        let mut second = open(&stream, From::Start);
        assert!(first.read(&mut buf).is_err(), "two decks read");
        assert_eq!(read_all(&mut second).len(), STOCK as usize);
    }

    /// Opening anew in the middle of a connection fails: what was heard is not read again.
    #[test]
    fn a_missed_open_goes_on_where_it_stood() {
        let stream = Stream::new();
        stream.push(&[1; 100]);
        stream.push(&[2; STOCK as usize]);
        stream.heard();
        open(&stream, From::Here).read_exact(&mut [0; 100]).unwrap();

        let mut reader = open(&stream, From::Here);
        let (start, at) = (reader.start, reader.at);
        reader.read_exact(&mut [0; 50]).unwrap();
        stream.missed(start, at, "no header".into());
        stream.push(&[3; LOW as usize * 2]);

        assert_eq!(read_all(&mut open(&stream, From::Here))[0], 2);
    }

    /// A read waiting for bytes ends once its deck is dropped.
    #[test]
    fn a_waiting_read_ends_with_its_deck() {
        let stream = Stream::new();
        stream.push(&[1; STOCK as usize]);
        let gone = Arc::new(AtomicBool::new(false));
        let asked = gone.clone();
        let dry = Dry::Wait(Arc::new(move || asked.load(Ordering::Acquire)));
        let Opening::Go(mut reader) = stream.open(From::Start, dry) else {
            panic!("not opened");
        };
        reader.opened().store(true, Ordering::Release);

        let (done, returned) = std::sync::mpsc::channel();
        std::thread::spawn(move || done.send(read_all(&mut reader).len()));
        assert!(returned.recv_timeout(NAP * 2).is_err(), "did not wait");
        gone.store(true, Ordering::Release);

        assert_eq!(returned.recv_timeout(NAP * 100), Ok(STOCK as usize));
    }
}
