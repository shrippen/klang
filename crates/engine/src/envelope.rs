//! The loudness of a whole file over time, for a waveform.
//!
//! ```text
//!  file ─▶ decode ─┬▶ mean square per chunk of frames ─▶ merged into `points` ─▶ RMS, 0..1
//!                  └▶ mono ─▶ klang_dsp::waveform: three bands, 50 values a second
//! ```
//! RMS, not peak: it follows what is heard, and a bar of peaks is nearly as tall in every
//! loud song. Chunks are kept, not the samples, so a long file costs a few kilobytes.

use std::ops::ControlFlow;
use std::path::Path;

use klang_dsp::waveform::{BANDS, BandMeter};

use crate::Error;
use crate::decode::each_block;

/// Frames per chunk: fine enough for any sensible number of points.
const CHUNK_FRAMES: usize = 1024;

/// Whether the bands are worth measuring: not where they would be thrown away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bands {
    Measure,
    Skip,
}

/// Both waveforms of a file.
#[derive(Debug)]
pub struct Waveforms {
    /// `points` RMS values over the whole song, the loudest 1.
    pub points: Vec<f32>,
    /// Low, mid and high, `klang_dsp::waveform::SLOTS_PER_SECOND` values a second.
    pub bands: [Vec<f32>; BANDS],
}

/// `points` values from 0 to 1 (the loudest is 1) for the file at `path`, and its bands
/// if `bands` asks for them (else empty), from one decoding. Blocking: decodes the whole file, which must be complete: a header's
/// length may be an estimate, so what decodes counts, and the caller hands only whole files.
pub fn waveforms(path: &Path, points: usize, bands: Bands) -> Result<Waveforms, Error> {
    let mut chunks = Chunks::default();
    let mut meter: Option<BandMeter> = None;
    let mut mono = Vec::new();
    each_block(path, |block| {
        let channels = block.channels;
        mono.clear();
        for frame in block.interleaved.chunks_exact(channels) {
            let power = frame.iter().map(|s| s * s).sum::<f32>() / channels as f32;
            chunks.push(power);
            mono.push(frame.iter().sum::<f32>() / channels as f32);
        }
        if bands == Bands::Measure {
            meter
                .get_or_insert_with(|| BandMeter::new(block.rate))
                .feed(&mono);
        }
        ControlFlow::Continue(())
    })
    .map_err(Error::Decode)?;

    if chunks.frames == 0 {
        return Err(Error::Decode("the file holds no audio".into()));
    }
    Ok(Waveforms {
        points: chunks.into_points(points),
        bands: meter.map(BandMeter::finish).unwrap_or_default(),
    })
}

/// Mean power per chunk of frames, as the file streams in.
#[derive(Default)]
struct Chunks {
    /// Sum of power and frames of each finished chunk.
    done: Vec<(f64, usize)>,
    sum: f64,
    count: usize,
    frames: usize,
}

impl Chunks {
    fn push(&mut self, power: f32) {
        self.sum += f64::from(power);
        self.count += 1;
        self.frames += 1;
        if self.count < CHUNK_FRAMES {
            return;
        }

        self.done.push((self.sum, self.count));
        self.sum = 0.0;
        self.count = 0;
    }

    /// `points` RMS values, scaled so the largest is 1 (all 0 for silence).
    fn into_points(mut self, points: usize) -> Vec<f32> {
        if self.count > 0 {
            self.done.push((self.sum, self.count));
        }

        let n = self.done.len();
        let rms: Vec<f32> = (0..points)
            .map(|bucket| {
                let from = bucket * n / points;
                let to = ((bucket + 1) * n / points).clamp(from + 1, n);
                let (sum, count) = self.done[from.min(n - 1)..to]
                    .iter()
                    .fold((0.0, 0), |(s, c), (cs, cc)| (s + cs, c + cc));
                (sum / count as f64).sqrt() as f32
            })
            .collect();

        let loudest = rms.iter().copied().fold(0.0, f32::max);
        if loudest <= 0.0 {
            return rms;
        }
        rms.iter().map(|value| value / loudest).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testwav;

    #[test]
    fn a_tone_gives_a_flat_envelope_of_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = testwav::tone_at(dir.path(), "t", 3, 440.0);
        let points = waveforms(&path, 30, Bands::Measure).unwrap().points;

        assert_eq!(points.len(), 30);
        assert!(points.iter().all(|p| (p - 1.0).abs() < 0.05), "{points:?}");
    }

    #[test]
    fn silence_after_a_tone_is_low_and_the_loudest_is_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = testwav::tone_then_silence(dir.path(), "h", 2, 2);
        let points = waveforms(&path, 40, Bands::Measure).unwrap().points;

        assert!((points[5] - 1.0).abs() < 0.05);
        assert!(points[35] < 0.01, "{}", points[35]);
    }

    #[test]
    fn one_decoding_gives_both_waveforms() {
        let dir = tempfile::tempdir().unwrap();
        let path = testwav::tone_at(dir.path(), "t", 3, 440.0);
        let wave = waveforms(&path, 30, Bands::Measure).unwrap();

        assert_eq!(wave.points.len(), 30);
        assert_eq!(wave.bands.map(|band| band.len()), [150; 3]);
    }

    #[test]
    fn bands_not_wanted_are_not_measured() {
        let dir = tempfile::tempdir().unwrap();
        let path = testwav::tone_at(dir.path(), "t", 1, 440.0);
        let wave = waveforms(&path, 30, Bands::Skip).unwrap();

        assert!(wave.bands.iter().all(Vec::is_empty));
    }

    /// A header may only estimate the length (an MP3 without a Xing header): what decodes
    /// is the song. Here the header promises twice the frames the file holds.
    #[test]
    fn a_file_shorter_than_its_header_says_still_has_a_waveform() {
        let dir = tempfile::tempdir().unwrap();
        let path = testwav::tone_at(dir.path(), "c", 4, 440.0);
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        let result = waveforms(&path, 30, Bands::Measure).map(|wave| wave.points);

        assert_eq!(result.map(|points| points.len()).ok(), Some(30));
    }
}
