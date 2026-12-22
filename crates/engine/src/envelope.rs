//! The loudness of a whole file over time, for a waveform.
//!
//! ```text
//!  file ─▶ decode ─▶ mean square per chunk of frames ─▶ merged into `points` ─▶ RMS, 0..1
//! ```
//! RMS, not peak: it follows what is heard, and a bar of peaks is nearly as tall in every
//! loud song. Chunks are kept, not the samples, so a long file costs a few kilobytes.

use std::path::Path;

use symphonia::core::errors::Error as Failure;
use symphonia::core::formats::TrackType;

use crate::Error;
use crate::decode::{audio_decoder, open_file};

/// Frames per chunk: fine enough for any sensible number of points.
const CHUNK_FRAMES: usize = 1024;
/// Share of the frames the container announces that must be decoded: less is a file
/// that is still growing or broke off.
const WHOLE_SHARE: f64 = 0.98;

/// `points` values from 0 to 1 (the loudest is 1) for the file at `path`. Blocking: decodes
/// the whole file, which must be complete; a short one gives an error, it is not waited for.
pub fn envelope(path: &Path, points: usize) -> Result<Vec<f32>, Error> {
    let fail = |why: String| Error::Decode(why);
    let mut format = open_file(path, Default::default(), None).map_err(fail)?;
    let track = format
        .first_track(TrackType::Audio)
        .ok_or_else(|| fail("no audio track".into()))?;
    let track_id = track.id;
    let announced = track.num_frames;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or_else(|| fail("no audio parameters".into()))?;
    let mut decoder = audio_decoder(&params).map_err(fail)?;

    let mut chunks = Chunks::default();
    let mut interleaved: Vec<f32> = Vec::new();
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Failure::DecodeError(_)) => continue,
            Err(_) => break,
        };

        let channels = decoded.num_planes().max(1);
        interleaved.clear();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        for frame in interleaved.chunks_exact(channels) {
            let power = frame.iter().map(|s| s * s).sum::<f32>() / channels as f32;
            chunks.push(power);
        }
    }

    if chunks.frames == 0 {
        return Err(fail("the file holds no audio".into()));
    }
    let short = announced.is_some_and(|n| (chunks.frames as f64) < n as f64 * WHOLE_SHARE);
    if short {
        return Err(fail("the file is not whole".into()));
    }
    Ok(chunks.into_points(points))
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
        let dir = testwav::dir("envelope-tone");
        let path = testwav::tone_at(&dir, "t", 3, 440.0);
        let points = envelope(&path, 30).unwrap();
        let _ = std::fs::remove_dir_all(dir);

        assert_eq!(points.len(), 30);
        assert!(points.iter().all(|p| (p - 1.0).abs() < 0.05), "{points:?}");
    }

    #[test]
    fn silence_after_a_tone_is_low_and_the_loudest_is_one() {
        let dir = testwav::dir("envelope-half");
        let path = testwav::tone_then_silence(&dir, "h", 2, 2);
        let points = envelope(&path, 40).unwrap();
        let _ = std::fs::remove_dir_all(dir);

        assert!((points[5] - 1.0).abs() < 0.05);
        assert!(points[35] < 0.01, "{}", points[35]);
    }

    #[test]
    fn a_file_cut_short_is_an_error() {
        let dir = testwav::dir("envelope-cut");
        let path = testwav::tone_at(&dir, "c", 4, 440.0);
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        let result = envelope(&path, 30);
        let _ = std::fs::remove_dir_all(dir);

        assert!(result.is_err(), "{result:?}");
    }
}
