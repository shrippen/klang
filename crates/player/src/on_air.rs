//! Receives the station the core asks for and keeps it on tape. A reader of the tape fills
//! the engine's stream; titles and state go into the core, each under the reception's take.
//!
//! ```text
//!  tuner ─▶ queue ─▶ writer thread ─▶ Tape ◀─ reader thread ─▶ Stream
//!   (never waits)        └─▶ core: the tape's ends, titles, state
//! ```

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use klang_engine::Stream;
use klang_live::{Reach, Sink, State, Station, Tuner};
use klang_navidrome::InternetRadio;

use crate::core::{Input, News, RadioOrigin};
use crate::library::Library;
use crate::tape::{Cursor, Limits, Step, Tape, TapeSpot};

/// Audio waiting to be written at most; more is lost, the reception is never held up.
const QUEUE_MOST: usize = 4 * 1024 * 1024;
/// The core is told the tape's ends this often.
const REPORT: Duration = Duration::from_millis(200);
/// Unread bytes of a stream above which the reader waits; the stream holds 1 MiB.
const AHEAD_MOST: u64 = 256 * 1024;
/// A new connection goes into the stream once it has this little left: a deck not opened
/// yet would begin at the newest one.
const NEXT_BELOW: u64 = 32 * 1024;
/// Bytes read from the tape at once.
const CHUNK: usize = 16 * 1024;
/// How often a reader without something to do looks again.
const POLL: Duration = Duration::from_millis(30);

/// What receives a station; dropping it stops.
enum Source {
    // Held for its drop.
    Network {
        _tuner: Tuner,
    },
    #[cfg(feature = "demo")]
    Demo {
        _broadcast: crate::demo::Broadcast,
    },
}

enum Item {
    Connected(String),
    Audio(Vec<u8>),
    News(News),
}

/// The station received, its tape and the reader of it; dropping it ends all of them.
pub(crate) struct Reception {
    source: Option<Source>,
    queue: Sender<(u64, Item)>,
    queued: Arc<AtomicUsize>,
    tape: Arc<Mutex<Tape>>,
    reader: Reader,
}

struct Feed {
    take: u64,
    queue: Sender<(u64, Item)>,
    queued: Arc<AtomicUsize>,
}

impl Feed {
    fn give(&self, item: Item) {
        // Fails only once the player ends.
        let _ = self.queue.send((self.take, item));
    }
}

/// Never waits: the receiving thread calls it, and whoever stops it waits for the call.
impl Sink for Feed {
    fn connected(&mut self, station: &Station) {
        self.give(Item::Connected(station.content_type.clone()));
    }

    fn audio(&mut self, bytes: &[u8]) {
        if self.queued.load(Ordering::Acquire) >= QUEUE_MOST {
            return;
        }
        self.queued.fetch_add(bytes.len(), Ordering::AcqRel);
        self.give(Item::Audio(bytes.to_vec()));
    }

    fn title(&mut self, title: &str) {
        self.give(Item::News(News::Title(title.to_string())));
    }

    fn state(&mut self, state: State) {
        self.give(Item::News(News::State(state)));
    }
}

/// Writes what was received, and tells the core. Ends with the last sender.
fn write(
    items: &Receiver<(u64, Item)>,
    queued: &AtomicUsize,
    tape: &Mutex<Tape>,
    facts: &Sender<Input>,
) {
    let began = Instant::now();
    let mut told: Option<(u64, Instant)> = None;
    for (take, item) in items {
        let mut tape = tape.lock().unwrap_or_else(PoisonError::into_inner);
        let news = match item {
            Item::Connected(content_type) => {
                tape.connect(&content_type, began.elapsed());
                None
            }
            Item::Audio(bytes) => {
                queued.fetch_sub(bytes.len(), Ordering::AcqRel);
                tape.append(&bytes, began.elapsed());
                None
            }
            Item::News(news) => Some(news),
        };
        let held = tape.held();
        drop(tape);

        // The ends before the news: a title is placed at the last one.
        let due = told.is_none_or(|(of, at)| of != take || at.elapsed() >= REPORT);
        if news.is_some() || due {
            told = Some((take, Instant::now()));
            let _ = facts.send(Input::Tape { take, held });
        }
        if let Some(news) = news {
            let _ = facts.send(Input::OnAir { take, news });
        }
    }
}

/// A thread that fills a stream from the tape; dropping it stops.
struct Reader {
    _wake: mpsc::Sender<()>,
}

impl Reader {
    fn start(tape: Arc<Mutex<Tape>>, stream: Stream, spot: TapeSpot) -> Reader {
        let (wake, woken) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("klang-tape".into())
            .spawn(move || read(&tape, &stream, spot, &woken));
        if let Err(why) = spawned {
            log::warn!("radio tape: {why}");
        }
        Reader { _wake: wake }
    }
}

fn read(tape: &Mutex<Tape>, stream: &Stream, spot: TapeSpot, woken: &mpsc::Receiver<()>) {
    let mut cursor = Cursor::new(spot);
    let mut buf = vec![0; CHUNK];
    // A connection that waits for the stream to empty.
    let mut next = None;
    loop {
        let unread = stream.unread();
        let step = match next.take() {
            Some(connect) => connect,
            None if unread >= AHEAD_MOST => Step::Wait,
            None => {
                let tape = tape.lock().unwrap_or_else(PoisonError::into_inner);
                tape.play(&mut cursor, &mut buf)
            }
        };
        let wait = match step {
            Step::Connect { content_type, head } if unread < NEXT_BELOW => {
                stream.connect(&content_type);
                stream.push(&head);
                Duration::ZERO
            }
            connect @ Step::Connect { .. } => {
                next = Some(connect);
                POLL
            }
            Step::Bytes(count) => {
                stream.push(&buf[..count]);
                Duration::ZERO
            }
            Step::Wait => POLL,
        };
        if woken.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    }
}

/// Where a reception gets a station from, and where its tape lies.
pub(crate) struct Wanted<'a> {
    pub(crate) library: &'a Library,
    pub(crate) radio: &'a InternetRadio,
    pub(crate) origin: &'a RadioOrigin,
    pub(crate) take: u64,
}

impl Reception {
    /// Returns at once.
    pub(crate) fn tune(
        wanted: &Wanted,
        stream: Stream,
        cache: &Path,
        facts: Sender<Input>,
    ) -> Reception {
        let (queue, items) = crossbeam_channel::unbounded();
        let queued = Arc::new(AtomicUsize::new(0));
        let tape = Arc::new(Mutex::new(Tape::new(Some(cache), Limits::KEPT)));
        let (ours, waiting) = (tape.clone(), queued.clone());
        let spawned = thread::Builder::new()
            .name("klang-tape-write".into())
            .spawn(move || write(&items, &waiting, &ours, &facts));
        if let Err(why) = spawned {
            log::warn!("radio tape: {why}");
        }

        let reader = Reader::start(tape.clone(), stream, TapeSpot::At(0.0));
        let mut reception = Reception {
            source: None,
            queue,
            queued,
            tape,
            reader,
        };
        reception.redial(wanted);
        reception
    }

    /// Reads the tape anew, from `spot` into `stream`.
    pub(crate) fn replay(&mut self, stream: Stream, spot: TapeSpot) {
        self.reader = Reader::start(self.tape.clone(), stream, spot);
    }

    pub(crate) fn hangup(&mut self) {
        self.source = None;
    }

    /// Receives the station, onto the tape there is. The demo's stations are made up:
    /// nothing is asked over the network.
    pub(crate) fn redial(&mut self, wanted: &Wanted) {
        let feed = Feed {
            take: wanted.take,
            queue: self.queue.clone(),
            queued: self.queued.clone(),
        };
        #[cfg(feature = "demo")]
        if crate::demo::is_station(&wanted.radio.stream_url) {
            let broadcast =
                crate::demo::Broadcast::start(wanted.library.clone(), &wanted.radio.id, feed);
            self.source = Some(Source::Demo {
                _broadcast: broadcast,
            });
            return;
        }

        #[cfg(not(feature = "demo"))]
        let _ = wanted.library;

        // Anyone can enter a station in the list: its address may not lead into the own
        // network.
        let reach = match wanted.origin {
            RadioOrigin::Server => Reach::Anywhere,
            RadioOrigin::Listed { .. } => Reach::Outside,
        };
        self.source = Some(Source::Network {
            _tuner: klang_live::tune(&wanted.radio.stream_url, reach, feed),
        });
    }
}
