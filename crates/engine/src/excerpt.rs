//! The head or tail of a file as mono at about 11 kHz, for beat analysis.
//!
//! ```text
//!  file ─▶ decode ─▶ mean of channels ─▶ block mean (low-pass + decimate) ─▶ head / tail window
//! ```
//! Follows kopuz's `daemon/core/src/plugin_excerpt.rs`, which the smart mix was tuned on.

use std::collections::VecDeque;
use std::path::Path;

use symphonia::core::errors::Error as Failure;
use symphonia::core::formats::TrackType;

use crate::Error;
use crate::decode::{audio_decoder, open_file};

/// Samples per second an excerpt comes close to.
const TARGET_RATE: f64 = 11_025.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Head,
    Tail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Excerpt {
    pub mono: Vec<f32>,
    pub rate: u32,
    /// Seconds into the track where `mono` begins.
    pub start: f64,
}

/// The first or last `seconds` of the file at `path`. Blocking: decodes the whole file
/// for a tail.
pub fn excerpt(path: &Path, end: End, seconds: f32) -> Result<Excerpt, Error> {
    let fail = |why: String| Error::Decode(why);
    let mut format = open_file(path).map_err(fail)?;
    let track = format
        .first_track(TrackType::Audio)
        .ok_or_else(|| fail("no audio track".into()))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or_else(|| fail("no audio parameters".into()))?;
    let mut decoder = audio_decoder(&params).map_err(fail)?;

    let mut window: Option<Window> = None;
    let mut interleaved = Vec::new();
    while let Ok(Some(packet)) = format.next_packet() {
        if window.as_ref().is_some_and(Window::full_head) {
            break;
        }
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Failure::DecodeError(_)) => continue,
            Err(_) => break,
        };

        let window = window.get_or_insert_with(|| Window::new(decoded.spec().rate(), end, seconds));
        let channels = decoded.num_planes().max(1);
        interleaved.clear();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        for frame in interleaved.chunks_exact(channels) {
            window.push(frame.iter().sum::<f32>() / channels as f32);
            if window.full_head() {
                break;
            }
        }
    }
    window
        .map(Window::finish)
        .ok_or_else(|| fail("the file holds no audio".into()))
}

/// The samples wanted of one end, kept as the file streams in.
struct Window {
    end: End,
    /// Input samples averaged into one output sample: a box low-pass before decimating.
    factor: usize,
    sum: f32,
    count: usize,
    rate: u32,
    keep: usize,
    samples: VecDeque<f32>,
    /// Output samples dropped off the front of a tail window.
    dropped: usize,
}

impl Window {
    fn new(rate_in: u32, end: End, seconds: f32) -> Window {
        let factor = (f64::from(rate_in) / TARGET_RATE).round().max(1.0) as usize;
        let rate = rate_in / factor as u32;
        let keep = (rate as f32 * seconds) as usize;
        Window {
            end,
            factor,
            sum: 0.0,
            count: 0,
            rate,
            keep,
            samples: VecDeque::with_capacity(keep + 1),
            dropped: 0,
        }
    }

    fn push(&mut self, sample: f32) {
        self.sum += sample;
        self.count += 1;
        if self.count < self.factor {
            return;
        }

        self.samples.push_back(self.sum / self.factor as f32);
        self.sum = 0.0;
        self.count = 0;
        if self.end == End::Tail && self.samples.len() > self.keep {
            self.samples.pop_front();
            self.dropped += 1;
        }
    }

    fn full_head(&self) -> bool {
        self.end == End::Head && self.samples.len() >= self.keep
    }

    fn finish(self) -> Excerpt {
        let start = self.dropped as f64 / f64::from(self.rate);
        Excerpt {
            mono: self.samples.into(),
            rate: self.rate,
            start,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_keeps_the_last_seconds_and_says_where_they_start() {
        let mut window = Window::new(44_100, End::Tail, 1.0);
        for _ in 0..44_100 * 3 {
            window.push(0.5);
        }
        let excerpt = window.finish();
        assert_eq!(excerpt.rate, 11_025);
        assert_eq!(excerpt.mono.len(), 11_025);
        assert!((excerpt.start - 2.0).abs() < 1e-3);
    }

    #[test]
    fn a_head_is_full_after_its_seconds() {
        let mut window = Window::new(48_000, End::Head, 2.0);
        for _ in 0..48_000 * 2 {
            window.push(0.0);
        }
        assert!(window.full_head());
        assert_eq!(window.finish().start, 0.0);
    }
}
