//! A song's waveform as kept on disk: the loudness over time, one YAML file per song.

use std::path::Path;

use crate::kept::Slot;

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
        let dir = std::env::temp_dir().join(format!("klang-wave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let points = vec![0.123_456; POINTS];

        let written = write(&dir, "../x", &points);
        let text = std::fs::read_to_string(dir.join("%2E%2E%2Fx.yaml")).unwrap();
        let read = read(&dir, "../x");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(text, "- 0.12\n".repeat(POINTS));
        assert_eq!(written[0], 0.12);
        assert_eq!(read, Some(written));
        assert_eq!(names.len(), 1, "the id stayed in the folder");
    }
}
