//! One playing file: a decoder fills a ring, the render thread reads it at any speed.
//!
//! ```text
//!  decode pool ──stereo frames──▶ ring (≈1 s) ──▶ read(speed) ──▶ cubic interpolation
//!  (offline: the read decodes what it needs itself, no thread, no timing)
//! ```
//! Speed 1 passes frames through unchanged. A plan's tempo keeps the pitch: then the stage
//! reads at 1 and stretches (`stage::bend`); only without a free stretcher is the deck read
//! at that speed, pitch bent with it.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::Track;
use crate::decode::{Decoder, FileFormat, Opening, Step};
use crate::stream::{self, Dry, Flow, Ring, Stream};

/// Seconds of decoded audio a deck holds ahead: 255 decks hold about 100 MB.
const AHEAD_S: usize = 1;
/// Frames the interpolation looks at: one behind, the current one, two ahead.
const TAPS: usize = 4;
/// Frames after the last real one, each a copy of it: what the interpolation looks ahead.
/// One more would be heard, as a gap before the next track.
const TAIL: usize = 2;
/// Seconds a deck holds before it takes another's place: more than the render thread mixes at
/// once after it moved to another output.
const STOCK_S: f64 = 0.25;

/// What the decoder tells the deck, and the deck the decoder.
pub(crate) struct Shared {
    /// Every frame is in the ring.
    done: AtomicBool,
    /// The deck was dropped; its decoder stops.
    pub(crate) stop: AtomicBool,
    /// Set once `failure` holds why: the render thread checks it without a lock.
    failed: AtomicBool,
    failure: Mutex<Option<String>>,
    /// The track's length in seconds as f64 bits; `UNKNOWN` until the decoder tells it.
    length_bits: AtomicU64,
    /// The file's own rate; 0 until the decoder tells it.
    file_rate: AtomicU32,
    /// The file's format, once; the render thread reads it without a lock.
    format: OnceLock<FileFormat>,
}

/// `length_bits` before the decoder tells the length.
const UNKNOWN: u64 = u64::MAX;

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            done: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            failure: Mutex::new(None),
            length_bits: AtomicU64::new(UNKNOWN),
            file_rate: AtomicU32::new(0),
            format: OnceLock::new(),
        }
    }
}

impl Shared {
    /// What the decoder learnt on opening the file.
    fn told(&self, decoder: &Decoder) {
        self.told_rate(decoder);
        let bits = decoder.length_s.map_or(UNKNOWN, f64::to_bits);
        self.length_bits.store(bits, Ordering::Release);
    }

    /// The rate, once: a decoder may know it only after its first frame.
    fn told_rate(&self, decoder: &Decoder) {
        if self.format.get().is_none()
            && let Some(format) = decoder.format()
        {
            let _ = self.format.set(format);
        }
        if self.file_rate.load(Ordering::Acquire) != 0 {
            return;
        }
        let rate = decoder.file_rate().unwrap_or(0);
        self.file_rate.store(rate, Ordering::Release);
    }

    fn length(&self) -> Option<f64> {
        let bits = self.length_bits.load(Ordering::Acquire);
        (bits != UNKNOWN).then(|| f64::from_bits(bits))
    }
}

/// Where a deck's decoder runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Decoding {
    /// In the decode pool, ahead of the render thread: playing to a device.
    Pool,
    /// Inside `read`, as much as it needs: offline rendering, the same result every run.
    Inline,
}

/// Opens decks at the engine's rate, decoding the engine's way.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opener {
    pub(crate) rate: u32,
    pub(crate) decoding: Decoding,
}

impl Opener {
    pub(crate) fn open(&self, track: Track, start_s: f64) -> Deck {
        match self.decoding {
            Decoding::Pool => Deck::open(track, self.rate, start_s),
            Decoding::Inline => Deck::inline(track, self.rate, start_s),
        }
    }
}

/// A new deck's claim on its track's stream; 0 for a file.
fn claim(track: &Track) -> u64 {
    track.stream.as_ref().map_or(0, Stream::claim)
}

/// The decoder of an inline deck and what it decoded but the ring had no room for.
struct Inline {
    /// `None` while a growing file is not ready to open.
    decoder: Option<Box<Decoder>>,
    from: stream::From,
    claim: u64,
    ring: Producer<f32>,
    frames: Vec<f32>,
    ended: bool,
}

pub(crate) struct Deck {
    pub(crate) track: Track,
    ring: Consumer<f32>,
    /// Set for an inline deck while its decoder has more.
    inline: Option<Inline>,
    shared: Arc<Shared>,
    rate: u32,
    /// Its frames per frame of the output: not 1 once the output's rate changed.
    pace: f64,
    start_s: f64,
    /// Frames taken from the ring so far.
    taken: u64,
    /// The interpolation window and the read position between its second and third frame.
    taps: [[f32; 2]; TAPS],
    filled: usize,
    frac: f64,
    /// Copies of the last frame appended after it so the window can run out.
    tail: usize,
    /// A loop: no frames appended at the end; the next round takes over the window.
    endless: bool,
    /// Its ring opens with a silent frame it does not need: it continues another window.
    skip: bool,
}

impl Deck {
    /// Starts decoding `track` from `start_s` seconds at `rate` in the decode pool.
    pub(crate) fn open(track: Track, rate: u32, start_s: f64) -> Deck {
        let (deck, feed) = Deck::pooled(track, rate, start_s);
        crate::decoders::submit(feed);
        deck
    }

    /// A deck and the feed a pool thread steps to fill it.
    fn pooled(track: Track, rate: u32, start_s: f64) -> (Deck, Feed) {
        let (producer, ring) = RingBuffer::new(rate as usize * 2 * AHEAD_S);
        let shared = Arc::new(Shared::default());
        let gone = shared.clone();
        let feed = Feed {
            dry: Dry::Wait(Arc::new(move || gone.stop.load(Ordering::Acquire))),
            track: track.clone(),
            from: stream::From::Start,
            claim: claim(&track),
            rate,
            start_s,
            ring: producer,
            shared: shared.clone(),
            file: File::Closed,
            // The window starts one frame early: a silent frame stands before the first one.
            frames: vec![0.0; 2],
        };
        let deck = Deck::with(track, ring, None, shared, rate, start_s);
        (deck, feed)
    }

    /// A pooled deck whose feed the test steps itself: a pool as late as it likes.
    #[cfg(test)]
    pub(crate) fn by_hand(track: Track, rate: u32, start_s: f64) -> (Deck, Feed) {
        Deck::pooled(track, rate, start_s)
    }

    /// Like `open`, but decoding inside `read`: no thread.
    fn inline(track: Track, rate: u32, start_s: f64) -> Deck {
        let (producer, ring) = RingBuffer::new(rate as usize * 2 * AHEAD_S);
        let shared = Arc::new(Shared::default());
        let claim = claim(&track);
        let turn = (claim, stream::From::Start);
        let opened = Decoder::for_track(&track, rate, start_s, turn, Dry::Report);
        let inline = match opened {
            Ok(opened) => {
                let mut from = stream::From::Start;
                let mut ended = false;
                let decoder = match opened {
                    Opening::Ready(decoder) => {
                        shared.told(&decoder);
                        from = stream::From::Here;
                        Some(decoder)
                    }
                    Opening::Wait => None,
                    Opening::Over => {
                        ended = true;
                        None
                    }
                };
                Some(Inline {
                    decoder,
                    from,
                    claim,
                    ring: producer,
                    // A silent frame stands before the first one, as on the thread.
                    frames: vec![0.0; 2],
                    ended,
                })
            }
            Err(why) => {
                fail(&shared, why);
                None
            }
        };
        Deck::with(track, ring, inline, shared, rate, start_s)
    }

    fn with(
        track: Track,
        ring: Consumer<f32>,
        inline: Option<Inline>,
        shared: Arc<Shared>,
        rate: u32,
        start_s: f64,
    ) -> Deck {
        Deck {
            track,
            ring,
            inline,
            shared,
            rate,
            pace: 1.0,
            start_s,
            taken: 0,
            taps: [[0.0; 2]; TAPS],
            filled: 0,
            frac: 0.0,
            tail: 0,
            endless: false,
            skip: false,
        }
    }

    /// Is read for an output of `rate` from now on. What it decodes stays as it is: it plays
    /// on without a gap, interpolated between its frames.
    pub(crate) fn play_at(&mut self, rate: u32) {
        self.pace = f64::from(self.rate) / f64::from(rate);
    }

    /// The rate it decodes to.
    pub(crate) fn rate(&self) -> u32 {
        self.rate
    }

    /// The rate of its file, once the decoder has opened it.
    pub(crate) fn file_rate(&self) -> Option<u32> {
        let rate = self.shared.file_rate.load(Ordering::Acquire);
        (rate != 0).then_some(rate)
    }

    pub(crate) fn format(&self) -> Option<FileFormat> {
        self.shared.format.get().copied()
    }

    /// Whether what it reads lies between two frames of its ring: interpolated, not as
    /// decoded. So after a mix changed its speed, or the output its rate.
    pub(crate) fn between(&self) -> bool {
        // Whole frames still to move on are no matter: a read leaves one behind.
        self.frac.fract() != 0.0 || self.pace != 1.0
    }

    /// Seconds into the track of the frame heard next.
    pub(crate) fn position(&self) -> f64 {
        // The ring starts with one silent frame, so the current tap (index 1) is real frame
        // `taken - filled`.
        let current = self.taken as f64 - self.filled as f64;
        self.start_s + (current.max(0.0) + self.frac) / f64::from(self.rate)
    }

    /// Seconds into the track it was opened at.
    pub(crate) fn started_s(&self) -> f64 {
        self.start_s
    }

    pub(crate) fn length(&self) -> Option<f64> {
        if self.track.stream.is_some() {
            return None;
        }
        self.track.length_s.or(self.shared.length())
    }

    /// Why the deck cannot play; the lock is taken only once it failed.
    pub(crate) fn failure(&self) -> Option<String> {
        if !self.shared.failed.load(Ordering::Acquire) {
            return None;
        }
        self.shared
            .failure
            .lock()
            .ok()
            .and_then(|failure| failure.clone())
    }

    /// A loop's deck: it ends on its last real frame, for the next round to carry on.
    pub(crate) fn endless(mut self) -> Deck {
        self.endless = true;
        self
    }

    /// Whether `read` of `frames` need not wait for the decoder. They are of the output's
    /// rate, the ring's of the deck's: after a change of rate the two differ.
    pub(crate) fn stocked(&self, frames: usize) -> bool {
        self.inline.is_some()
            || self.shared.done.load(Ordering::Acquire)
            || self.ring.slots() >= (frames as f64 * self.pace).ceil() as usize * 2
    }

    /// Every real frame left the ring; the window may still hold some.
    pub(crate) fn drained(&self) -> bool {
        self.shared.done.load(Ordering::Acquire) && self.ring.is_empty()
    }

    /// `next`, a loop's next round, takes over this window: no frame lost or doubled at
    /// the seam.
    pub(crate) fn carry_on(&mut self, mut next: Deck) {
        next.taps = self.taps;
        next.filled = self.filled;
        next.frac = self.frac;
        next.skip = true;
        next.endless = true;
        *self = next;
    }

    /// Moves on, unheard, to `seconds` into the track; false while the decoder has not
    /// got that far.
    pub(crate) fn skip_to(&mut self, seconds: f64) -> bool {
        loop {
            if !self.prime() {
                return false;
            }
            if self.position() >= seconds {
                return true;
            }
            self.shift();
        }
    }

    /// Every frame was read.
    pub(crate) fn finished(&self) -> bool {
        self.shared.done.load(Ordering::Acquire) && self.ring.is_empty() && self.tail >= TAIL
    }

    /// Fills `out` (interleaved stereo) at `speed`, returns the frames written.
    /// Fewer than asked means the decoder is behind or the track is over.
    pub(crate) fn read(&mut self, speed: f64, out: &mut [f32]) -> usize {
        let frames = out.len() / 2;

        for index in 0..frames {
            if !self.arrive() {
                return index;
            }
            let frame = cubic(&self.taps, self.frac as f32);
            out[index * 2] = frame[0];
            out[index * 2 + 1] = frame[1];

            self.frac += speed * self.pace;
        }
        frames
    }

    /// Moves the window on by the whole frames `frac` holds, which may be more than it is
    /// wide; false while the ring runs dry on the way: the rest is left for the next call.
    fn arrive(&mut self) -> bool {
        while self.prime() {
            if self.frac < 1.0 {
                return true;
            }
            self.frac -= 1.0;
            self.shift();
        }
        false
    }

    /// Whether it can take another's place: it has some stock, or all there is. An inline
    /// deck decodes as it is read.
    pub(crate) fn ready(&mut self) -> bool {
        let stock = (STOCK_S * f64::from(self.rate)) as usize * 2;
        let stocked = self.inline.is_some()
            || self.shared.done.load(Ordering::Acquire)
            || self.ring.slots() >= stock;
        stocked && self.prime()
    }

    /// Fills the window; false while the ring is empty and the track not over.
    fn prime(&mut self) -> bool {
        while self.filled < TAPS {
            let Some(frame) = self.pull() else {
                return false;
            };
            self.taps[self.filled] = frame;
            self.filled += 1;
        }
        true
    }

    fn shift(&mut self) {
        self.taps.rotate_left(1);
        self.filled -= 1;
    }

    /// The next frame of the ring. Once the track is over its last one again: read between
    /// its frames (another rate), it leads to the next song, not down to silence.
    fn pull(&mut self) -> Option<[f32; 2]> {
        if self.ring.slots() < 2 {
            self.decode_inline();
        }
        if self.skip && self.ring.slots() >= 2 {
            let _ = self.ring.pop();
            let _ = self.ring.pop();
            self.skip = false;
            // That may have been all the ring held.
            if self.ring.slots() < 2 {
                self.decode_inline();
            }
        }
        if self.ring.slots() >= 2 {
            let left = self.ring.pop().ok()?;
            let right = self.ring.pop().ok()?;
            self.taken += 1;
            return Some([left, right]);
        }
        let done = self.shared.done.load(Ordering::Acquire);
        if !done || self.tail >= TAIL || self.endless {
            return None;
        }
        self.tail += 1;
        Some(match self.filled {
            0 => [0.0; 2],
            filled => self.taps[filled - 1],
        })
    }
}

impl Deck {
    /// An inline deck decodes until the ring holds a frame or the track is over.
    fn decode_inline(&mut self) {
        let Some(inline) = self.inline.as_mut() else {
            return;
        };
        let outcome = loop {
            let decoder = inline.decoder.as_mut();
            if decoder.is_some_and(|d| d.flow(held(&inline.ring)) == Flow::Filling) {
                return;
            }
            let fits = inline.ring.slots().min(inline.frames.len()) & !1;
            for sample in inline.frames.drain(..fits) {
                let _ = inline.ring.push(sample);
            }
            if self.ring.slots() >= 2 {
                return;
            }
            if inline.ended {
                break Ok(());
            }
            let Some(decoder) = inline.decoder.as_mut() else {
                let (rate, turn) = (self.rate, (inline.claim, inline.from));
                match Decoder::for_track(&self.track, rate, self.start_s, turn, Dry::Report) {
                    Ok(Opening::Ready(decoder)) => {
                        self.shared.told(&decoder);
                        inline.decoder = Some(decoder);
                        inline.from = stream::From::Here;
                    }
                    Ok(Opening::Over) => inline.ended = true,
                    // Not ready: the deck runs dry like an underrun.
                    Ok(Opening::Wait) => return,
                    Err(why) => break Err(why),
                }
                continue;
            };
            match decoder.next(&mut inline.frames) {
                Ok(Step::More) => self.shared.told_rate(decoder),
                Ok(Step::Wait) => return,
                Ok(Step::End) => inline.ended = true,
                Ok(Step::Again) => inline.decoder = None,
                Err(why) => break Err(why),
            }
        };
        // Over or failed: nothing more to decode.
        self.inline = None;
        match outcome {
            Ok(()) => self.shared.done.store(true, Ordering::Release),
            Err(why) => fail(&self.shared, why),
        }
    }
}

impl Drop for Deck {
    /// Tells the decoder to stop and lets it end on its own: the render thread drops decks
    /// and must not wait for a decoder that is mid-packet or sleeping.
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

/// Catmull-Rom between the second and third tap; `t = 0` is the second tap exactly.
pub(crate) fn cubic(taps: &[[f32; 2]; TAPS], t: f32) -> [f32; 2] {
    let mut out = [0.0; 2];
    for (channel, value) in out.iter_mut().enumerate() {
        let [p0, p1, p2, p3] = [
            taps[0][channel],
            taps[1][channel],
            taps[2][channel],
            taps[3][channel],
        ];
        let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
        let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
        let c = -0.5 * p0 + 0.5 * p2;
        *value = ((a * t + b) * t + c) * t + p1;
    }
    out
}

/// Where a feed's file stands.
enum File {
    /// Opened on the pool's first round, so the render thread never opens a file.
    Closed,
    Open(Box<Decoder>),
    /// Every packet decoded; what is left goes into the ring.
    Over,
}

/// A deck's decoder as the pool holds it: the file, what is decoded but not yet in the
/// ring, and the ring's filling end.
pub(crate) struct Feed {
    track: Track,
    from: stream::From,
    claim: u64,
    rate: u32,
    start_s: f64,
    ring: Producer<f32>,
    pub(crate) shared: Arc<Shared>,
    file: File,
    frames: Vec<f32>,
    /// What a stream's read does without bytes.
    dry: Dry,
}

impl Feed {
    /// A stream may hold its thread for long: see the decode pool.
    pub(crate) fn streams(&self) -> bool {
        self.track.stream.is_some()
    }

    /// Its thread did not start: the deck fails.
    pub(crate) fn give_up(&self, why: &std::io::Error) {
        fail(
            &self.shared,
            format!("no thread to decode the stream: {why}"),
        );
    }

    /// One round: opens the file the first time, moves what fits into the ring, and
    /// decodes one packet when the ring has room. Whether it did work, and whether there
    /// is more to do.
    pub(crate) fn step(&mut self) -> (bool, bool) {
        if matches!(self.file, File::Closed) {
            return self.open();
        }
        // A stream that ran out holds back what it decoded until it has gathered enough.
        if let File::Open(decoder) = &mut self.file
            && decoder.flow(held(&self.ring)) == Flow::Filling
        {
            return (false, true);
        }
        let fits = self.ring.slots().min(self.frames.len()) & !1;
        for sample in self.frames.drain(..fits) {
            let _ = self.ring.push(sample);
        }
        if !self.frames.is_empty() {
            return (fits > 0, true);
        }
        let File::Open(decoder) = &mut self.file else {
            // Over and all in the ring: the deck has every frame.
            self.shared.done.store(true, Ordering::Release);
            return (true, false);
        };
        match decoder.next(&mut self.frames) {
            Ok(Step::More) => {
                self.shared.told_rate(decoder);
                (true, true)
            }
            // Waiting for the download: no work, come back later.
            Ok(Step::Wait) => (false, true),
            Ok(Step::End) => {
                self.file = File::Over;
                (true, true)
            }
            Ok(Step::Again) => {
                self.file = File::Closed;
                (true, true)
            }
            Err(why) => {
                fail(&self.shared, why);
                (true, false)
            }
        }
    }

    fn open(&mut self) -> (bool, bool) {
        let dry = self.dry.clone();
        let turn = (self.claim, self.from);
        match Decoder::for_track(&self.track, self.rate, self.start_s, turn, dry) {
            Ok(Opening::Ready(decoder)) => {
                self.shared.told(&decoder);
                self.file = File::Open(decoder);
                self.from = stream::From::Here;
                (true, true)
            }
            Ok(Opening::Over) => {
                self.file = File::Over;
                (true, true)
            }
            // Waiting for bytes: no work, come back later.
            Ok(Opening::Wait) => (false, true),
            Err(why) => {
                fail(&self.shared, why);
                (true, false)
            }
        }
    }
}

fn held(ring: &Producer<f32>) -> Ring {
    if ring.slots() == ring.buffer().capacity() {
        return Ring::Empty;
    }
    Ring::Holds
}

fn fail(shared: &Shared, why: String) {
    log::warn!("decode failed: {why}");
    if let Ok(mut failure) = shared.failure.lock() {
        *failure = Some(why);
    }
    shared.failed.store(true, Ordering::Release);
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod tests;
