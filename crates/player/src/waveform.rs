//! A song's waveforms as kept on disk, one YAML file per song each: the loudness over time
//! (`waves-1/`), and the fine one in three bands (`bands-1/`).
//!
//! The fine one has 50 values a second and band, far too many for a YAML list (a line per
//! value, over 250 KB for five minutes). Each band is one string instead, a character a
//! value, 64 levels: 45 KB for five minutes, under 200 KB for the longest file kept.
//!
//! ```text
//!  rate: 50
//!  low: //zz8411…      'A' is silence, '/' the loudest of the song
//!  mid: AABCfg…
//!  high: AAAAAA…
//! ```

use std::path::Path;

use klang_dsp::waveform::{BANDS, SLOTS_PER_SECOND};
use serde::{Deserialize, Serialize};

use crate::kept::Slot;

/// Of the kept waveforms. It goes up when one is measured otherwise (how many points, what
/// a point says), so none measured before is taken for one of now.
pub(crate) const VERSION: u32 = 1;

/// Values per waveform: enough for a wide bar, small to keep and send.
pub(crate) const POINTS: usize = 300;

/// Digits kept after the point: a bar is some hundred pixels tall at most.
const ROUND: f32 = 100.0;

/// The kept values of song `id`; `None` if there are none or they are not `POINTS` long.
pub(crate) fn read(dir: &Path, id: &str) -> Option<Vec<f32>> {
    let points: Vec<f32> = Slot::of(dir, id).read()?;
    (points.len() == POINTS).then_some(points)
}

/// Keeps `points` for song `id`, rounded.
pub(crate) fn write(dir: &Path, id: &str, points: &[f32]) -> Vec<f32> {
    let rounded: Vec<f32> = points.iter().map(|p| (p * ROUND).round() / ROUND).collect();
    Slot::of(dir, id).write(&rounded);
    rounded
}

/// Of the kept fine waveforms; as `VERSION`.
pub(crate) const FINE_VERSION: u32 = 1;

/// The characters of the levels, the quietest first (those of base64).
const LEVELS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A song's waveform in three bands over time, `rate` values a second. Each character is
/// one value: its place in the base64 alphabet, 0 to 63, is the square root of the loudness
/// (the loudest of the song 1), so that quiet parts keep steps of their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FineWave {
    pub rate: u32,
    pub low: String,
    pub mid: String,
    pub high: String,
}

impl FineWave {
    /// Of `bands` (low, mid, high; 0 to 1) as the engine measures them.
    fn of(bands: &[Vec<f32>; BANDS]) -> FineWave {
        let [low, mid, high] = bands.each_ref().map(|band| {
            let level = |value: &f32| {
                let at = value.clamp(0.0, 1.0).sqrt() * (LEVELS.len() - 1) as f32;
                char::from(LEVELS[at.round() as usize])
            };
            band.iter().map(level).collect::<String>()
        });
        FineWave {
            rate: SLOTS_PER_SECOND,
            low,
            mid,
            high,
        }
    }

    /// A file cut off at a line's end still reads: the bands are as long as each other.
    fn is_whole(&self) -> bool {
        self.rate > 0
            && !self.low.is_empty()
            && self.low.len() == self.mid.len()
            && self.low.len() == self.high.len()
    }
}

/// The kept fine waveform of song `id`.
pub(crate) fn read_fine(dir: &Path, id: &str) -> Option<FineWave> {
    Slot::of(dir, id).read().filter(FineWave::is_whole)
}

/// Keeps the fine waveform of `bands` for song `id`.
pub(crate) fn write_fine(dir: &Path, id: &str, bands: &[Vec<f32>; BANDS]) -> FineWave {
    let fine = FineWave::of(bands);
    Slot::of(dir, id).write(&fine);
    fine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_kept_rounded_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let points = vec![0.123_456; POINTS];

        let written = write(dir.path(), "../x", &points);
        let text = std::fs::read_to_string(dir.path().join("%2E%2E%2Fx.yaml")).unwrap();
        let read = read(dir.path(), "../x");
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();

        assert_eq!(text, "- 0.12\n".repeat(POINTS));
        assert_eq!(written[0], 0.12);
        assert_eq!(read, Some(written));
        assert_eq!(names.len(), 1, "the id stayed in the folder");
    }

    #[test]
    fn a_fine_waveform_is_kept_a_character_a_value() {
        let dir = tempfile::tempdir().unwrap();
        let bands = [vec![0.0, 0.25, 1.0], vec![1.0; 3], vec![0.0; 3]];

        let written = write_fine(dir.path(), "s", &bands);
        let text = std::fs::read_to_string(dir.path().join("s.yaml")).unwrap();

        assert_eq!(text, "rate: 50\nlow: Ag/\nmid: ///\nhigh: AAA\n");
        assert_eq!(read_fine(dir.path(), "s"), Some(written));
    }

    /// Twenty minutes, the longest file kept (`grid::too_long`).
    #[test]
    fn the_longest_song_takes_under_200_kilobytes() {
        let dir = tempfile::tempdir().unwrap();
        let slots = 20 * 60 * SLOTS_PER_SECOND as usize;
        let bands = [vec![0.5; slots], vec![0.5; slots], vec![0.5; slots]];

        write_fine(dir.path(), "long", &bands);
        let size = std::fs::metadata(dir.path().join("long.yaml"))
            .unwrap()
            .len();

        assert!(size < 200_000, "{size}");
    }

    #[test]
    fn a_fine_waveform_short_of_a_band_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("s.yaml");
        std::fs::write(&file, "rate: 50\nlow: AB\nmid: AB\nhigh: A\n").unwrap();

        assert_eq!(read_fine(dir.path(), "s"), None);
    }
}
