//! The head, the tail or all of a file as mono at about 11 kHz, for beat analysis.
//!
//! ```text
//!  file ─▶ decode ─▶ mean of channels ─▶ block mean (low-pass + decimate) ─▶ head / tail window
//!                                                                            (or all of it)
//! ```
//! The smart mix is tuned on this excerpt, so keep the window and rate.

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::path::Path;

use crate::Error;
use klang_dsp::End;

use crate::decode::each_block;

/// Samples per second an excerpt comes close to.
const TARGET_RATE: f64 = 11_025.0;
/// Samples reserved at most before the file says more: about five minutes.
const MOST_RESERVED: usize = 1 << 22;

#[derive(Debug, Clone, PartialEq)]
pub struct Excerpt {
    pub mono: Vec<f32>,
    pub rate: u32,
    /// Seconds into the track where `mono` begins.
    pub start: f64,
}

/// The whole file at `path`, as `excerpt` gives an end of it. Blocking.
pub fn whole_mono(path: &Path) -> Result<Excerpt, Error> {
    excerpt(path, End::Head, f32::INFINITY)
}

/// The first or last `seconds` of the file at `path`. Blocking: decodes the whole file
/// for a tail.
pub fn excerpt(path: &Path, end: End, seconds: f32) -> Result<Excerpt, Error> {
    let mut window: Option<Window> = None;
    each_block(path, |block| {
        let window = window.get_or_insert_with(|| Window::new(block.rate, end, seconds));
        let channels = block.channels;
        for frame in block.interleaved.chunks_exact(channels) {
            window.push(frame.iter().sum::<f32>() / channels as f32);
            if window.full_head() {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    })
    .map_err(Error::Decode)?;

    window
        .map(Window::finish)
        .ok_or_else(|| Error::Decode("the file holds no audio".into()))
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
            samples: VecDeque::with_capacity(keep.saturating_add(1).min(MOST_RESERVED)),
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
    use crate::testwav;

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

    #[test]
    fn head_and_tail_of_a_file_are_its_block_means() {
        let dir = testwav::dir("excerpt-tone");
        let path = testwav::tone_at(&dir, "t", 3, 440.0);
        let head = excerpt(&path, End::Head, 1.0).unwrap();
        let tail = excerpt(&path, End::Tail, 1.0).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(dir);

        // Both channels are equal, so the left one is the mean; 48 kHz is decimated by 4.
        let left: Vec<f32> = bytes[44..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|f| f32::from(i16::from_le_bytes([f[0], f[1]])) / 32_768.0)
            .collect();
        let means: Vec<f32> = left
            .as_chunks::<4>()
            .0
            .iter()
            .map(|block| block.iter().sum::<f32>() / 4.0)
            .collect();
        assert_eq!((head.rate, head.start), (12_000, 0.0));
        assert_eq!(head.mono, means[..12_000]);
        assert_eq!((tail.rate, tail.start), (12_000, 2.0));
        assert_eq!(tail.mono, means[24_000..]);
    }

    #[test]
    fn the_whole_file_is_head_and_more() {
        let dir = testwav::dir("excerpt-whole");
        let path = testwav::tone_at(&dir, "t", 3, 440.0);
        let all = whole_mono(&path).unwrap();
        let head = excerpt(&path, End::Head, 1.0).unwrap();
        let _ = std::fs::remove_dir_all(dir);

        assert_eq!((all.rate, all.start, all.mono.len()), (12_000, 0.0, 36_000));
        assert_eq!(all.mono[..12_000], head.mono);
    }

    #[test]
    fn a_broken_packet_is_skipped() {
        let dir = testwav::dir("excerpt-broken");
        let broken = testwav::adpcm(&dir, "b", &[Some(1), None, Some(2)]);
        let whole = testwav::adpcm(&dir, "w", &[Some(1), Some(2)]);
        let ends = [End::Head, End::Tail];
        let results = ends.map(|end| {
            (
                excerpt(&broken, end, 10.0).unwrap(),
                excerpt(&whole, end, 10.0).unwrap(),
            )
        });
        let _ = std::fs::remove_dir_all(dir);

        for (broken, whole) in results {
            assert_eq!(broken.mono.len(), testwav::ADPCM_FRAMES * 2 / 4);
            assert_eq!(broken, whole);
        }
    }
}
