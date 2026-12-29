//! A song's waveform as kept on disk: the loudness over time, one YAML file per song.

use std::path::Path;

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
}
