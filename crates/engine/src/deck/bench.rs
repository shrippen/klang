//! A test bench for streams in the decode pool: a station delivers by a plan on a clock of
//! the test's, and the gaps at the deck's output are counted.
//!
//! ```text
//!  clock: push what is due ─▶ play 10 ms ─▶ wait until the decoder rests ─▶ …
//!  decoder (a thread, `Feed::step` as in the pool) rests: nothing to do, or in a read
//! ```
//! The decoder is so infinitely fast, and every run takes the same course.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use super::*;

/// Played per tick.
const TICKS_PER_S: usize = 100;
const KIB: usize = 1024;
/// What a deck wants unread before it goes on: the stream's `STOCK`.
const STOCK_KIB: usize = 32;
/// And seconds of audio, after it ran out.
const REFILL_S: f64 = 3.0;
/// Bytes unread at the start.
const STARTS_KIB: [usize; 3] = [32, 48, 64];
/// When a station drops out, and for how long.
const DROPOUT_AT_S: f64 = 6.0;
const DROPOUT_S: f64 = 3.0;
/// From a torn connection to the next one.
const RECONNECT_S: f64 = 2.0;
/// Played after the cushion of a slow station is gone: a pause or two more.
const AFTER_S: f64 = 15.0;
/// The longest run of a slow station: what has a cushion for more cannot run out in it.
const LONGEST_S: f64 = 60.0;
/// The length of a run in time.
const IN_TIME_S: f64 = 16.0;

/// A station: a fixture sent again and again at its own bitrate.
#[derive(Debug, Clone, Copy)]
struct Station {
    name: &'static str,
    file: &'static str,
    content_type: &'static str,
    /// The deck's rate.
    rate: u32,
}

const fn station(
    name: &'static str,
    file: &'static str,
    content_type: &'static str,
    rate: u32,
) -> Station {
    Station {
        name,
        file,
        content_type,
        rate,
    }
}

/// Seconds of audio in the file, decoded: more than it was made from, by the padding.
fn seconds_of(path: &Path) -> f64 {
    let mut seconds = 0.0;
    crate::decode::each_block(path, |block| {
        let frames = block.interleaved.len() / block.channels;
        seconds += frames as f64 / f64::from(block.rate);
        std::ops::ControlFlow::Continue(())
    })
    .unwrap();
    seconds
}

const STATIONS: [Station; 7] = [
    station("mp3 64", "e.mp3", "audio/mpeg", 48_000),
    station("mp3 128", "a.mp3", "audio/mpeg", 48_000),
    station("mp3 320", "c.mp3", "audio/mpeg", 48_000),
    station("aac 128", "d.aac", "audio/aac", 44_100),
    station("vorbis", "c.ogg", "application/ogg", 48_000),
    station("opus 128", "e.opus", "application/ogg", 48_000),
    station("opus 256", "d.opus", "application/ogg", 48_000),
];

/// How the bytes arrive.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Plan {
    /// Evenly, at so many percent of the bitrate.
    Even(u32),
    /// In time, 16 KiB at once.
    Chunks,
    /// In time, two seconds at once.
    Bursts,
    /// Nothing for a while, then all that was missed at once.
    Dropout,
    /// The connection tears; a new one begins with a burst.
    Reconnect,
}

#[derive(Debug, Default, PartialEq)]
enum Rests {
    #[default]
    Busy,
    /// Its last step had nothing to do: it waits for `go`.
    Idle,
    Done,
}

#[derive(Debug, Default)]
struct Rest {
    decoder: Rests,
    /// Times a read found nothing and went to wait.
    parks: u64,
    go: bool,
}

#[derive(Default)]
struct Turns {
    rest: Mutex<Rest>,
    changed: Condvar,
}

impl Turns {
    fn lock(&self) -> MutexGuard<'_, Rest> {
        self.rest.lock().unwrap()
    }

    fn tell(&self, change: impl FnOnce(&mut Rest)) {
        change(&mut self.lock());
        self.changed.notify_all();
    }

    fn until(&self, done: impl Fn(&Rest) -> bool) {
        let mut rest = self.lock();
        while !done(&rest) {
            rest = self.changed.wait(rest).unwrap();
        }
    }

    /// The decode thread: steps as the pool does.
    fn decode(&self, mut feed: Feed) {
        while !feed.shared.stop.load(Ordering::Acquire) {
            let (worked, more) = feed.step();
            if !more {
                break;
            }
            if !worked {
                self.tell(|rest| rest.decoder = Rests::Idle);
                self.until(|rest| rest.go);
                self.tell(|rest| rest.go = false);
            }
        }
        self.tell(|rest| rest.decoder = Rests::Done);
    }

    /// Runs `deliver`, then lets the decoder work until it rests again.
    fn settle(&self, deliver: impl FnOnce() -> bool) {
        let parks = self.lock().parks;
        let delivered = deliver();
        let idle = self.lock().decoder == Rests::Idle;
        if idle {
            self.tell(|rest| {
                rest.decoder = Rests::Busy;
                rest.go = true;
            });
        }
        // A decoder in a read with nothing new stays there.
        if delivered || idle {
            self.until(|rest| rest.decoder != Rests::Busy || rest.parks > parks);
        }
    }
}

/// The sending end of a run.
struct Sending {
    stream: Stream,
    station: Station,
    bytes: Vec<u8>,
    plan: Plan,
    start: usize,
    /// Bytes pushed of the running connection.
    sent: usize,
    torn: bool,
}

impl Sending {
    /// Bytes the connection has delivered by `t`.
    fn due(&self, t: f64, per_s: f64) -> usize {
        let even = |t: f64, share: f64| self.start + (per_s * t * share) as usize;
        match self.plan {
            Plan::Even(percent) => even(t, f64::from(percent) / 100.0),
            Plan::Chunks => self.start + (per_s * t) as usize / (16 * KIB) * (16 * KIB),
            Plan::Bursts => even((t / 2.0).floor() * 2.0, 1.0),
            Plan::Dropout if (DROPOUT_AT_S..DROPOUT_AT_S + DROPOUT_S).contains(&t) => {
                even(DROPOUT_AT_S, 1.0)
            }
            Plan::Dropout => even(t, 1.0),
            Plan::Reconnect if t < DROPOUT_AT_S => even(t, 1.0),
            Plan::Reconnect if t < DROPOUT_AT_S + RECONNECT_S => self.sent,
            Plan::Reconnect => {
                STOCK_KIB * KIB + (per_s * (t - DROPOUT_AT_S - RECONNECT_S)) as usize
            }
        }
    }

    /// Pushes what is due at `t`; whether that was anything.
    fn deliver(&mut self, t: f64, per_s: f64) -> bool {
        let back = DROPOUT_AT_S + RECONNECT_S;
        if self.plan == Plan::Reconnect && !self.torn && t >= back {
            self.stream.connect(self.station.content_type);
            (self.torn, self.sent) = (true, 0);
        }
        let due = self.due(t, per_s).max(self.sent);
        if due == self.sent {
            return false;
        }
        self.stream.push(&self.bytes[self.sent..due]);
        self.sent = due;
        true
    }
}

/// The silences after the first sound.
#[derive(Debug, Default)]
struct Gaps {
    /// Seconds of each.
    lengths: Vec<f64>,
    /// Seconds played between one and the next.
    between: Vec<f64>,
    /// The last one had not ended with the run.
    open: bool,
}

impl Gaps {
    fn of(heard: &[(usize, usize)], rate: u32) -> Gaps {
        let mut gaps = Gaps::default();
        let (mut started, mut silent, mut played) = (false, 0, 0);
        for &(got, asked) in heard {
            if got > 0 && silent > 0 {
                gaps.lengths.push(silent as f64 / f64::from(rate));
                (silent, played) = (0, 0);
            }
            played += got;
            started |= got > 0;
            if !started || got == asked {
                continue;
            }
            if silent == 0 && !gaps.lengths.is_empty() {
                gaps.between.push(played as f64 / f64::from(rate));
            }
            silent += asked - got;
        }
        if silent > 0 {
            gaps.lengths.push(silent as f64 / f64::from(rate));
            gaps.open = true;
        }
        gaps
    }

    fn summary(&self) -> String {
        let longest = self.lengths.iter().copied().fold(0.0, f64::max);
        let sum: f64 = self.lengths.iter().sum();
        format!(
            "{} gaps, longest {longest:.2} s, sum {sum:.2} s",
            self.lengths.len()
        )
    }
}

/// Seconds a run takes, of a station whose start stock lasts `ahead` seconds.
fn length(plan: Plan, ahead: f64) -> f64 {
    let Plan::Even(percent @ ..100) = plan else {
        return IN_TIME_S;
    };
    let missing = 1.0 - f64::from(percent) / 100.0;
    let drained = (ahead + AHEAD_S as f64) / missing;
    (drained + AFTER_S).min(LONGEST_S)
}

struct Run {
    station: Station,
    plan: Plan,
    start_kib: usize,
    gaps: Gaps,
    /// Seconds of audio a stream that ran out gathers before it goes on.
    stock_s: f64,
}

impl Run {
    fn new(station: Station, plan: Plan, start_kib: usize) -> Run {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let file = std::fs::read(dir.join(station.file)).unwrap();
        let start = start_kib * KIB;
        let stream = Stream::new();
        stream.connect(station.content_type);
        let mut sender = Sending {
            stream: stream.clone(),
            station,
            bytes: Vec::new(),
            plan,
            start,
            sent: 0,
            torn: false,
        };
        let per_s = file.len() as f64 / seconds_of(&dir.join(station.file));
        let seconds = length(plan, start as f64 / per_s);
        let needed = start + (per_s * seconds) as usize + STOCK_KIB * KIB;
        sender.bytes = file.repeat(needed / file.len() + 2);

        let track = Track {
            id: "s".into(),
            path: "".into(),
            gain_db: 0.0,
            length_s: None,
            growing: None,
            stream: Some(stream),
        };
        let heard = Run::play(track, sender, per_s, seconds);
        Run {
            station,
            plan,
            start_kib,
            gaps: Gaps::of(&heard, station.rate),
            stock_s: ((STOCK_KIB * KIB) as f64 / per_s).max(REFILL_S),
        }
    }

    /// Frames got and asked for, tick by tick.
    fn play(track: Track, mut sender: Sending, per_s: f64, seconds: f64) -> Vec<(usize, usize)> {
        let rate = sender.station.rate;
        let (mut deck, mut feed) = Deck::pooled(track, rate, 0.0);
        let turns = Arc::new(Turns::default());
        let (theirs, shared) = (turns.clone(), feed.shared.clone());
        feed.dry = Dry::Wait(Arc::new(move || {
            theirs.tell(|rest| rest.parks += 1);
            shared.stop.load(Ordering::Acquire)
        }));
        sender.deliver(0.0, per_s);
        let theirs = turns.clone();
        let decoder = std::thread::spawn(move || theirs.decode(feed));
        turns.until(|rest| rest.decoder != Rests::Busy || rest.parks > 0);

        let asked = rate as usize / TICKS_PER_S;
        let mut out = vec![0.0; 2 * asked];
        let heard = (1..=(seconds * TICKS_PER_S as f64) as usize)
            .map(|tick| {
                let t = tick as f64 / TICKS_PER_S as f64;
                turns.settle(|| sender.deliver(t, per_s));
                let got = deck.read(1.0, &mut out);
                turns.settle(|| false);
                (got, asked)
            })
            .collect();

        drop(deck);
        // A read waiting looks every nap whether its deck is gone.
        turns.tell(|rest| rest.go = true);
        decoder.join().unwrap();
        heard
    }

    /// What this run does against its plan's bounds.
    fn broken(&self) -> Option<String> {
        let gaps = &self.gaps;
        let why = match self.plan {
            Plan::Even(100) => (!gaps.lengths.is_empty()).then_some("a gap"),
            Plan::Even(_) => {
                // The last pause may be cut off by the run's end.
                let whole = gaps.lengths.len() - usize::from(gaps.open);
                if gaps.between.iter().any(|&s| s < self.stock_s) {
                    Some("played less than the stock between two pauses")
                } else {
                    let short = gaps.lengths[..whole]
                        .iter()
                        .any(|&s| s < self.stock_s / 2.0);
                    short.then_some("a short pause")
                }
            }
            _ => (gaps.lengths.len() > 1).then_some("more than one pause"),
        };
        why.map(|why| {
            let (name, kib) = (self.station.name, self.start_kib);
            format!("{name}, {kib} KiB: {why} ({})", gaps.summary())
        })
    }
}

/// Every station at every start stock, a few at a time.
fn bench(plan: Plan) {
    let runs: Vec<(Station, usize)> = STATIONS
        .iter()
        .flat_map(|&station| STARTS_KIB.map(|kib| (station, kib)))
        .collect();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..workers.min(runs.len()) {
            scope.spawn(|| {
                while let Some(&(station, kib)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // Run first: the lock must not be held meanwhile.
                    let run = Run::new(station, plan, kib);
                    done.lock().unwrap().push(run);
                }
            });
        }
    });

    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|run| (run.station.name, run.start_kib));
    let broken: Vec<String> = done.iter().filter_map(Run::broken).collect();
    assert!(broken.is_empty(), "{plan:?}:\n{}", broken.join("\n"));
}

#[test]
fn in_time_there_is_no_gap() {
    bench(Plan::Even(100));
}

#[test]
fn at_85_percent_the_pauses_are_long() {
    bench(Plan::Even(85));
}

#[test]
fn at_97_percent_the_pauses_are_long() {
    bench(Plan::Even(97));
}

#[test]
fn in_chunks_of_16_kib_it_pauses_once_at_most() {
    bench(Plan::Chunks);
}

#[test]
fn in_bursts_it_pauses_once_at_most() {
    bench(Plan::Bursts);
}

#[test]
fn after_a_dropout_it_pauses_once_at_most() {
    bench(Plan::Dropout);
}

#[test]
fn over_a_new_connection_it_pauses_once_at_most() {
    bench(Plan::Reconnect);
}
