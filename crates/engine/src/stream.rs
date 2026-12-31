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
//! plays it (paused), and then the newest is what is wanted. MP3 and AAC decoders skip to
//! the next whole frame, Ogg to the next page. An Ogg title whose header was dropped cannot
//! be decoded: after [`LOST`] bytes without audio the source fails with [`STREAM_LOST`].
//!
//! One deck reads: the newest. An older one ends with what it has decoded.
//!
//! A connection is complete once the next one is told, also one without a byte yet: what is
//! left of it opens, however little. One that does not open is given up for good.
//!
//! Only the filler and the decode side take the lock, never the render thread.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSource;

/// Why a source failed whose stream lost its thread: connecting anew helps.
pub const STREAM_LOST: &str = "the stream lost its thread, connect anew";
/// Bytes kept at most: 65 s at 128 kbit/s.
const CAPACITY: usize = 1024 * 1024;
/// Unread bytes before a connection is opened, and the least wanted after running out: 4 s
/// at 64 kbit/s, 2 s at 128, 0.8 s at 320. A deck holds 1 s decoded on top; what a station
/// sends ahead of time stays as a cushion.
const STOCK: u64 = 32 * 1024;
/// Seconds of audio wanted to go on after running out, at the bitrate of the last packets:
/// a station late by 2 s once is likely to be late again.
const REFILL_S: f64 = 3.0;
/// About how many seconds of packets the bitrate is taken from: a station may change it in
/// the middle of a connection.
const RATE_S: f64 = 3.0;
/// The weight the old bitrate keeps into a new title: enough while none of its packets is
/// decoded, soon nothing beside them.
const CARRIED_S: f64 = 0.1;
/// While no packet of a new title is decoded its bitrate is unknown: the old one asks for
/// this much at most. 2 s at 256 kbit/s, 8 s at 64.
const UNKNOWN_MOST: u64 = 2 * STOCK;
/// The most bytes wanted for that: 6 s at 320 kbit/s.
const REFILL_MOST: u64 = CAPACITY as u64 / 4;
/// Where a read cannot wait (decoding inside the mixer core), less than this unread is
/// short: more than a packet or page takes.
const WHOLE: u64 = 16 * 1024;
/// After opening failed, so much more is waited for before the next try.
const RETRY: u64 = 16 * 1024;
/// The most one read gives. symphonia reads ahead what a read gives it: bytes fetched and
/// not decoded would be missing from what counts as unread.
const READ_MOST: usize = 2 * 1024;
/// A connection that does not open with this much is no audio klang knows.
const HOPELESS: u64 = 512 * 1024;
/// Bytes read without decoded audio before the decoder gives up the connection: eight of the
/// largest Ogg pages, more than the tags or junk a station puts between two packets (32 s
/// at 128 kbit/s).
const LOST: u64 = HOPELESS;
/// The unread bytes a filler from a store keeps in the stream: past [`HOPELESS`], so that a
/// connection that is no audio is given up, and well within [`CAPACITY`], so that nothing
/// unread is dropped.
pub const FILL_AHEAD: u64 = HOPELESS + HOPELESS / 8;
const _: () = assert!(FILL_AHEAD < CAPACITY as u64 / 4 * 3);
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
    /// See [`Stream::keep_order`].
    ordered: AtomicBool,
    /// The newest deck's claim: only it reads.
    claims: AtomicU64,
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
            missed: 0,
            over: None,
        };
        Stream(Arc::new(Shared {
            inner: Mutex::new(inner),
            more: Condvar::new(),
            heard: AtomicBool::new(false),
            ordered: AtomicBool::new(false),
            claims: AtomicU64::new(0),
        }))
    }
}

/// Where a deck's decoder begins to read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum From {
    /// A new deck, while nothing was heard: at the newest connection's first byte, kept in
    /// order at the oldest one not given up.
    Start,
    /// The same deck after a connection or a broken one: where the one before stopped.
    Here,
}

/// What a decoder and its reader tell each other.
#[derive(Debug, Default)]
pub(crate) struct Meter {
    /// Set once the header is read: from then on an empty buffer is waited for, so that no
    /// packet is cut off, and the bytes between two packets are counted.
    opened: AtomicBool,
    /// Bytes read since the last decoded packet.
    read: AtomicU64,
    /// A read went to wait for bytes since [`Supply::flow`] last looked.
    waited: AtomicBool,
}

impl Meter {
    pub(crate) fn opened(&self) {
        self.read.store(0, Ordering::Release);
        self.opened.store(true, Ordering::Release);
    }

    pub(crate) fn packet(&self) {
        self.read.store(0, Ordering::Release);
    }

    /// Too much was read without audio.
    pub(crate) fn lost(&self) -> bool {
        self.opened.load(Ordering::Acquire) && self.read.load(Ordering::Acquire) >= LOST
    }
}

/// What a read does when nothing is there.
#[derive(Clone)]
pub(crate) enum Dry {
    /// It reports the end at once: decoding inside the mixer core.
    Report,
    /// It waits for more until the flag says its deck is gone.
    Wait(Arc<dyn Fn() -> bool + Send + Sync>),
}

/// Whether a deck's stream plays or fills up. [`Supply::flow`] alone decides it, for the
/// decode pool and for decoding inside the mixer core.
///
/// ```text
///  Playing ── the ring ran out and the decoder was short of bytes ──▶ Filling
///     ▲               (nothing is decoded, nothing goes into the ring)    │
///     └── REFILL_S unread, or no byte will follow, or another deck reads ─┘
/// ```
/// Short: a read had to wait (pool), or would have had to (less than [`WHOLE`] unread).
/// REFILL_S is at least STOCK, which is also what [`Stream::open`] asks for.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(crate) enum Flow {
    #[default]
    Playing,
    Filling,
}

/// What the deck's ring holds when its decoder is about to add to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Ring {
    Empty,
    Holds,
}

/// A decoder's side of the connection it reads.
pub(crate) struct Supply {
    stream: Stream,
    claim: u64,
    start: u64,
    dry: Dry,
    meter: Arc<Meter>,
    flow: Flow,
    /// Of the last packets decoded: their bytes and seconds, for the bitrate. Older ones
    /// fade out of both.
    bytes: f64,
    seconds: f64,
    /// A new title began and none of its packets is decoded.
    unheard: bool,
}

impl Supply {
    /// Unread bytes wanted to go on.
    fn refill(&self) -> u64 {
        if self.seconds <= 0.0 {
            return STOCK;
        }
        let wanted = REFILL_S * self.bytes / self.seconds;
        let most = if self.unheard {
            UNKNOWN_MOST
        } else {
            REFILL_MOST
        };
        (wanted as u64).clamp(STOCK, most)
    }

    /// Whether decoded audio may go on into the ring.
    pub(crate) fn flow(&mut self, ring: Ring) -> Flow {
        let waited = self.meter.waited.swap(false, Ordering::AcqRel);
        let inner = self.stream.lock();
        let unread = inner.unread(self.start);
        let short = match self.dry {
            Dry::Report => unread < WHOLE,
            Dry::Wait(_) => waited,
        };
        if ring == Ring::Empty && short {
            self.flow = Flow::Filling;
        }
        if unread >= self.refill() || inner.closed(self.start) || !self.stream.owns(self.claim) {
            self.flow = Flow::Playing;
        }
        self.flow
    }

    /// Why the source failed, if its filler said so.
    pub(crate) fn failure(&self) -> Option<String> {
        match &self.stream.lock().over {
            Some(Over::Failed(why)) => Some(why.clone()),
            _ => None,
        }
    }

    /// Whether this deck is still the one that reads.
    pub(crate) fn owned(&self) -> bool {
        self.stream.owns(self.claim)
    }

    /// The header is read.
    pub(crate) fn opened(&self) {
        self.meter.opened();
    }

    /// A packet was decoded.
    pub(crate) fn packet(&mut self, bytes: usize, seconds: f64) {
        self.meter.packet();
        self.unheard = false;
        self.bytes += bytes as f64;
        self.seconds += seconds;
        self.weigh_at_most(RATE_S);
    }

    /// Another title begins, perhaps at another bitrate.
    pub(crate) fn new_title(&mut self) {
        self.unheard = true;
        self.weigh_at_most(CARRIED_S);
    }

    /// Lets the bitrate so far count for at most `seconds` of packets.
    fn weigh_at_most(&mut self, seconds: f64) {
        if self.seconds <= seconds {
            return;
        }
        self.bytes *= seconds / self.seconds;
        self.seconds = seconds;
    }

    /// Too much was read without audio.
    pub(crate) fn lost(&self) -> bool {
        self.meter.lost()
    }

    /// What follows the connection, which the decoder is through with.
    pub(crate) fn after(&self) -> After {
        self.stream.after(self.start)
    }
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

    /// For a filler that reads from a store and may be connections ahead: a deck begins
    /// with the oldest one kept, not with the newest as for a station in real time.
    pub fn keep_order(&self) {
        self.0.ordered.store(true, Ordering::Release);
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

    /// The bytes pushed and not read yet: who reads from a store, not a station in real
    /// time, keeps them well below what the buffer holds.
    pub fn unread(&self) -> u64 {
        let inner = self.lock();
        inner.written() - inner.cursor.max(inner.base)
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

    /// For a new deck: it reads from now on, the ones before no more. Safe on the render
    /// thread.
    pub(crate) fn claim(&self) -> u64 {
        self.0.claims.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Whether the deck with `claim` is still the newest.
    pub(crate) fn owns(&self, claim: u64) -> bool {
        self.0.claims.load(Ordering::Acquire) == claim
    }

    fn finish(&self, over: Over) {
        self.lock().over = Some(over);
        self.0.more.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A reader for the next decoder, once there is enough to open.
    pub(crate) fn open(&self, claim: u64, from: From, dry: Dry) -> Opening {
        let mut inner = self.lock();
        if !self.owns(claim) {
            return Opening::Over;
        }
        if let Some(Over::Failed(why)) = &inner.over {
            return Opening::Failed(why.clone());
        }
        if from == From::Start && !self.0.heard.load(Ordering::Acquire) {
            let begin = match self.0.ordered.load(Ordering::Acquire) {
                true => inner.connections.front(),
                false => inner.connections.back(),
            };
            let begin = begin.map_or(0, |connection| connection.start);
            inner.cursor = begin;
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
        Opening::Go(Reader {
            at: inner.cursor,
            stream: self.clone(),
            claim,
            start,
            dry,
            meter: Arc::default(),
        })
    }

    /// Opening a reader of the connection at `start`, from `at` on, failed with `why`: more
    /// may help, or the next connection.
    pub(crate) fn missed(&self, start: u64, at: u64, why: String) -> Opening {
        let mut inner = self.lock();
        if let Some(next) = inner.end_of(start) {
            // Forgotten, so that no deck begins with it again.
            inner.cursor = next;
            inner.move_on();
            return Opening::Wait;
        }
        // In the middle of a connection (also: its start was dropped), e.g. an Ogg title
        // whose header is gone: waiting brings none.
        if at > start {
            return Opening::Failed(STREAM_LOST.into());
        }
        if inner.over.is_some() || inner.written().saturating_sub(start) >= HOPELESS {
            return Opening::Failed(why);
        }
        inner.missed = inner.written() + RETRY;
        // What the try read is read again.
        inner.cursor = at;
        Opening::Wait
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
    claim: u64,
    /// The offset its connection starts at.
    pub(crate) start: u64,
    /// Where it began to read.
    pub(crate) at: u64,
    dry: Dry,
    meter: Arc<Meter>,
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

    /// For the decoder that was opened on this reader.
    pub(crate) fn supply(&self) -> Supply {
        Supply {
            stream: self.stream.clone(),
            claim: self.claim,
            start: self.start,
            dry: self.dry.clone(),
            meter: self.meter.clone(),
            flow: Flow::Playing,
            bytes: 0.0,
            seconds: 0.0,
            unheard: false,
        }
    }

    fn may_wait(&self) -> bool {
        match &self.dry {
            Dry::Report => false,
            Dry::Wait(gone) => self.meter.opened.load(Ordering::Acquire) && !gone(),
        }
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.meter.lost() {
            return Err(std::io::Error::other(STREAM_LOST));
        }
        let mut inner = self.stream.lock();
        loop {
            if !self.stream.owns(self.claim) {
                return Err(std::io::Error::other("another deck reads the stream"));
            }
            inner.cursor = inner.cursor.max(inner.base);
            let most = buf.len().min(READ_MOST);
            let count = inner.unread(self.start).min(most as u64) as usize;
            if count > 0 {
                let from = (inner.cursor - inner.base) as usize;
                for (to, byte) in buf.iter_mut().zip(inner.bytes.range(from..from + count)) {
                    *to = *byte;
                }
                inner.cursor += count as u64;
                self.meter.read.fetch_add(count as u64, Ordering::AcqRel);
                return Ok(count);
            }
            if inner.closed(self.start) || !self.may_wait() {
                return Ok(0);
            }
            self.meter.waited.store(true, Ordering::Release);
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

    /// As a new deck would.
    fn open(stream: &Stream, from: From) -> Reader {
        match stream.open(stream.claim(), from, Dry::Report) {
            Opening::Go(reader) => reader,
            _ => panic!("not opened"),
        }
    }

    /// One second at 128 kbit/s after a title at 320: 3 s of the new one are wanted, not of
    /// their mean.
    #[test]
    fn a_new_title_soon_outweighs_the_old_bitrate() {
        let stream = Stream::new();
        stream.push(&[1; STOCK as usize]);
        let mut supply = open(&stream, From::Start).supply();
        (0..100).for_each(|_| supply.packet(1_200, 0.03));

        supply.new_title();
        (0..50).for_each(|_| supply.packet(320, 0.02));

        let wanted = supply.refill();
        assert!((48_000..56_000).contains(&wanted), "{wanted} bytes");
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
        let again = stream.open(stream.claim(), From::Here, Dry::Report);
        assert!(matches!(again, Opening::Over));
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

    /// No header will come to a reader that began mid-connection.
    #[test]
    fn a_failed_open_mid_connection_loses_the_stream() {
        let stream = Stream::new();
        stream.push(&[1; STOCK as usize + 100]);
        stream.heard();
        open(&stream, From::Here).read_exact(&mut [0; 100]).unwrap();
        let reader = open(&stream, From::Here);

        let next = stream.missed(reader.start, reader.at, "no header".into());

        assert!(matches!(next, Opening::Failed(why) if why == STREAM_LOST));
    }

    #[test]
    fn unread_counts_what_no_deck_has_read() {
        let stream = Stream::new();
        assert_eq!(stream.unread(), 0);
        stream.push(&[1; CAPACITY]);
        stream.push(&[2; 100]);
        assert_eq!(stream.unread(), CAPACITY as u64);

        open(&stream, From::Start)
            .read_exact(&mut [0; 100])
            .unwrap();

        assert_eq!(stream.unread(), CAPACITY as u64 - 100);
    }

    /// A read waiting for bytes ends once its deck is dropped.
    #[test]
    fn a_waiting_read_ends_with_its_deck() {
        let stream = Stream::new();
        stream.push(&[1; STOCK as usize]);
        let gone = Arc::new(AtomicBool::new(false));
        let asked = gone.clone();
        let dry = Dry::Wait(Arc::new(move || asked.load(Ordering::Acquire)));
        let Opening::Go(mut reader) = stream.open(stream.claim(), From::Start, dry) else {
            panic!("not opened");
        };
        reader.supply().opened();

        let (done, returned) = std::sync::mpsc::channel();
        std::thread::spawn(move || done.send(read_all(&mut reader).len()));
        assert!(returned.recv_timeout(NAP * 2).is_err(), "did not wait");
        gone.store(true, Ordering::Release);

        assert_eq!(returned.recv_timeout(NAP * 100), Ok(STOCK as usize));
    }
}
