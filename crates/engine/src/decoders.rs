//! The decode pool: a few threads keep every playing deck's ring filled, round by round,
//! instead of one thread per deck. A deck hands its feed over and only reads the ring.
//!
//! ```text
//!  Deck::open ──feed──▶ channel ──▶ pool thread: open the file, then per round one
//!                                    packet into each feed whose ring has room
//! ```

use std::sync::OnceLock;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};

use crate::deck::Feed;

/// Threads at most, however many cores there are.
const MAX_THREADS: usize = 6;
/// Threads at least, so one slow file does not hold up the others.
const MIN_THREADS: usize = 2;
/// How long a thread whose feeds are all full waits before it looks again.
const IDLE: Duration = Duration::from_millis(5);

static POOL: OnceLock<Sender<Feed>> = OnceLock::new();

/// Starts the pool, so its threads do not start on the render thread with the first deck.
pub(crate) fn warm() {
    POOL.get_or_init(start);
}

/// Hands `feed` to the pool; the pool starts with the first feed.
pub(crate) fn submit(feed: Feed) {
    let pool = POOL.get_or_init(start);
    let _ = pool.send(feed);
}

/// How many threads decode.
pub(crate) fn threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(MIN_THREADS, usize::from);
    (cores / 2).clamp(MIN_THREADS, MAX_THREADS)
}

fn start() -> Sender<Feed> {
    let (feeds, queue) = crossbeam_channel::unbounded();
    for index in 0..threads() {
        let queue = queue.clone();
        // Detached: the pool serves the whole process.
        let _ = std::thread::Builder::new()
            .name(format!("klang-decode-{index}"))
            .spawn(move || serve(&queue));
    }
    feeds
}

/// One pool thread: takes new feeds, drops the ones whose deck is gone or which are done,
/// and decodes a packet into each that has room.
fn serve(queue: &Receiver<Feed>) {
    let mut mine: Vec<Feed> = Vec::new();
    loop {
        if mine.is_empty() {
            let Ok(feed) = queue.recv() else {
                return;
            };
            mine.push(feed);
        }
        mine.extend(queue.try_iter());

        let mut busy = false;
        mine.retain_mut(|feed| {
            if feed.shared.stop.load(Ordering::Acquire) {
                return false;
            }
            let (worked, more) = feed.step();
            busy |= worked;
            more
        });
        if !busy {
            std::thread::sleep(IDLE);
        }
    }
}
