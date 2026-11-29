//! One playing file: a decode thread fills a ring, the render thread reads it at any speed.
//!
//! ```text
//!  decode thread ──stereo frames──▶ ring (≈2 s) ──▶ read(speed) ──▶ cubic interpolation
//! ```
//! Speed 1 passes frames through unchanged; a plan's 0.98 or 1.03 bends pitch with tempo,
//! like a turntable.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::Track;
use crate::decode::{Decoder, Step};

/// Seconds of decoded audio a deck holds ahead.
const AHEAD_S: usize = 2;
/// How long a full ring makes the decode thread wait.
const WAIT: Duration = Duration::from_millis(10);
/// Frames the interpolation looks at: one behind, the current one, two ahead.
const TAPS: usize = 4;

/// What the decode thread tells the deck.
#[derive(Default)]
struct Shared {
    /// Every frame is in the ring.
    done: AtomicBool,
    /// The deck was dropped; the thread stops.
    stop: AtomicBool,
    failure: Mutex<Option<String>>,
    length_s: Mutex<Option<f64>>,
}

pub(crate) struct Deck {
    pub(crate) track: Track,
    ring: Consumer<f32>,
    shared: Arc<Shared>,
    rate: u32,
    start_s: f64,
    /// Frames taken from the ring so far.
    taken: u64,
    /// The interpolation window and the read position between its second and third frame.
    taps: [[f32; 2]; TAPS],
    filled: usize,
    frac: f64,
    /// Zero frames appended after the last real one so the window can run out.
    tail: usize,
}

impl Deck {
    /// Starts decoding `track` from `start_s` seconds at `rate`.
    pub(crate) fn open(track: Track, rate: u32, start_s: f64) -> Deck {
        let (producer, ring) = RingBuffer::new(rate as usize * 2 * AHEAD_S);
        let shared = Arc::new(Shared::default());

        let path = track.path.clone();
        let thread_shared = shared.clone();
        // Detached: the thread ends itself once `stop` is set (see Drop).
        let _ = std::thread::Builder::new()
            .name("klang-decode".into())
            .spawn(move || decode_loop(&path, rate, start_s, producer, &thread_shared));

        Deck {
            track,
            ring,
            shared,
            rate,
            start_s,
            taken: 0,
            taps: [[0.0; 2]; TAPS],
            filled: 0,
            frac: 0.0,
            tail: 0,
        }
    }

    /// Seconds into the track of the frame heard next.
    pub(crate) fn position(&self) -> f64 {
        // The ring starts with one silent frame, so the current tap (index 1) is real frame
        // `taken - filled`.
        let current = self.taken as f64 - self.filled as f64;
        self.start_s + (current.max(0.0) + self.frac) / f64::from(self.rate)
    }

    pub(crate) fn start_s(&self) -> f64 {
        self.start_s
    }

    pub(crate) fn length(&self) -> Option<f64> {
        let decoded = self.shared.length_s.lock().ok().and_then(|length| *length);
        self.track.length_s.or(decoded)
    }

    pub(crate) fn failure(&self) -> Option<String> {
        self.shared
            .failure
            .lock()
            .ok()
            .and_then(|failure| failure.clone())
    }

    /// Every frame was read.
    pub(crate) fn finished(&self) -> bool {
        self.shared.done.load(Ordering::Acquire) && self.ring.is_empty() && self.tail >= TAPS
    }

    /// Fills `out` (interleaved stereo) at `speed`, returns the frames written.
    /// Fewer than asked means the decoder is behind or the track is over.
    pub(crate) fn read(&mut self, speed: f64, out: &mut [f32]) -> usize {
        let frames = out.len() / 2;

        for index in 0..frames {
            if !self.prime() {
                return index;
            }
            let frame = cubic(&self.taps, self.frac as f32);
            out[index * 2] = frame[0];
            out[index * 2 + 1] = frame[1];

            self.frac += speed;
            while self.frac >= 1.0 {
                self.frac -= 1.0;
                self.shift();
            }
        }
        frames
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

    /// The next frame of the ring, or silence once the track is over.
    fn pull(&mut self) -> Option<[f32; 2]> {
        if self.ring.slots() >= 2 {
            let left = self.ring.pop().ok()?;
            let right = self.ring.pop().ok()?;
            self.taken += 1;
            return Some([left, right]);
        }
        if !self.shared.done.load(Ordering::Acquire) || self.tail >= TAPS {
            return None;
        }
        self.tail += 1;
        Some([0.0; 2])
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
fn cubic(taps: &[[f32; 2]; TAPS], t: f32) -> [f32; 2] {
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

fn decode_loop(
    path: &std::path::Path,
    rate: u32,
    start_s: f64,
    mut ring: Producer<f32>,
    shared: &Shared,
) {
    let mut decoder = match Decoder::open(path, rate, start_s) {
        Ok(decoder) => decoder,
        Err(why) => return fail(shared, why),
    };
    if let Ok(mut length) = shared.length_s.lock() {
        *length = decoder.length_s;
    }

    // The window starts one frame early: a silent frame stands before the first one.
    let mut frames: Vec<f32> = vec![0.0; 2];
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        if !push(&mut ring, &mut frames, shared) {
            return;
        }
        match decoder.next(&mut frames) {
            Ok(Step::More) => {}
            Ok(Step::End) => break,
            Err(why) => return fail(shared, why),
        }
    }

    if push_all(&mut ring, &mut frames, shared) {
        shared.done.store(true, Ordering::Release);
    }
}

/// Moves what fits from `frames` into the ring; waits while the ring is full. False on stop.
fn push(ring: &mut Producer<f32>, frames: &mut Vec<f32>, shared: &Shared) -> bool {
    while ring.slots() < frames.len().min(ring.buffer().capacity() / 2) {
        if shared.stop.load(Ordering::Acquire) {
            return false;
        }
        std::thread::sleep(WAIT);
    }

    let fits = ring.slots().min(frames.len()) & !1;
    for sample in frames.drain(..fits) {
        let _ = ring.push(sample);
    }
    true
}

fn push_all(ring: &mut Producer<f32>, frames: &mut Vec<f32>, shared: &Shared) -> bool {
    while !frames.is_empty() {
        if !push(ring, frames, shared) {
            return false;
        }
    }
    true
}

fn fail(shared: &Shared, why: String) {
    log::warn!("decode failed: {why}");
    if let Ok(mut failure) = shared.failure.lock() {
        *failure = Some(why);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A silent 16-bit stereo WAV of `seconds`.
    fn silent_wav(path: &std::path::Path, seconds: u32) {
        let data = RATE * seconds * 4;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&RATE.to_le_bytes());
        bytes.extend_from_slice(&(RATE * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        bytes.resize(bytes.len() + data as usize, 0);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn dropping_a_deck_never_waits_for_its_decoder() {
        // The render thread drops decks; waiting there would starve the output.
        let path = std::env::temp_dir().join(format!("klang-deck-{}.wav", std::process::id()));
        silent_wav(&path, 10);
        let track = Track {
            id: "a".into(),
            path: path.clone(),
            gain_db: 0.0,
            length_s: None,
        };

        let mut slowest = Duration::ZERO;
        for _ in 0..20 {
            let deck = Deck::open(track.clone(), RATE, 0.0);
            // Let the decoder fill the ring and wait for room.
            std::thread::sleep(Duration::from_millis(60));
            let start = std::time::Instant::now();
            drop(deck);
            slowest = slowest.max(start.elapsed());
        }
        std::fs::remove_file(&path).unwrap();
        assert!(
            slowest < Duration::from_millis(1),
            "a drop took {slowest:?}"
        );
    }

    #[test]
    fn cubic_at_zero_is_the_current_frame() {
        let taps = [[0.1, 0.2], [0.3, 0.4], [0.5, 0.6], [0.7, 0.8]];
        assert_eq!(cubic(&taps, 0.0), [0.3, 0.4]);
    }

    #[test]
    fn cubic_follows_a_straight_line() {
        let taps = [[0.0, 0.0], [1.0, -1.0], [2.0, -2.0], [3.0, -3.0]];
        let mid = cubic(&taps, 0.5);
        assert!((mid[0] - 1.5).abs() < 1e-6);
        assert!((mid[1] + 1.5).abs() < 1e-6);
    }
}
