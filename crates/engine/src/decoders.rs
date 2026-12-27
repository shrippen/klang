//! The decode pool: a few threads keep every playing deck's ring filled, instead of one
//! thread per deck. A deck hands its feed over and only reads the ring.
//!
//! ```text
//!  Deck::open ──feed──▶ queue ──▶ any free pool thread: open the file, or one packet
//!                         ▲                            into the ring
//!                         └──────── the feed goes back ──┘
//! ```
//! Feeds circle through one queue, so the work spreads over the threads and a file slow
//! to open holds up only the thread that opens it.
//!
//! A stream's feed leaves the pool for a thread of its own: its decoder waits inside a
//! packet for bytes that may never come.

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
        let (queue, back) = (queue.clone(), feeds.clone());
        // Detached: the pool serves the whole process.
        let _ = std::thread::Builder::new()
            .name(format!("klang-decode-{index}"))
            .spawn(move || serve(&queue, &back));
    }
    feeds
}

/// One pool thread: takes the next feed, drops it once its deck is gone or it is done,
/// otherwise does one step and puts it back. When a whole round of feeds had nothing to
/// do (every ring full), it rests a moment.
fn serve(queue: &Receiver<Feed>, back: &Sender<Feed>) {
    let mut idle = 0;
    loop {
        let Ok(mut feed) = queue.recv() else {
            return;
        };
        if feed.shared.stop.load(Ordering::Acquire) {
            continue;
        }
        if feed.streams() {
            alone(feed);
            continue;
        }
        let (worked, more) = feed.step();
        if more {
            let _ = back.send(feed);
        }
        if worked {
            idle = 0;
            continue;
        }
        idle += 1;
        if idle > queue.len() {
            std::thread::sleep(IDLE);
            idle = 0;
        }
    }
}

/// Runs `feed` on a thread of its own until its deck is gone or it is done. Started from
/// a pool thread, not from the render thread.
fn alone(feed: Feed) {
    // The feed follows once the thread stands: without one it stays here, to fail.
    let (give, take) = crossbeam_channel::bounded::<Feed>(1);
    let run = move || {
        if let Ok(feed) = take.recv() {
            to_end(feed);
        }
    };
    let spawned = std::thread::Builder::new()
        .name("klang-stream".into())
        .spawn(run);
    match spawned {
        Ok(_) => {
            let _ = give.send(feed);
        }
        Err(why) => feed.give_up(&why),
    }
}

fn to_end(mut feed: Feed) {
    while !feed.shared.stop.load(Ordering::Acquire) {
        let (worked, more) = feed.step();
        if !more {
            return;
        }
        if !worked {
            std::thread::sleep(IDLE);
        }
    }
}
