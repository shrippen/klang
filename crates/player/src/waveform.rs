//! A song's waveform as kept on disk: the loudness over time, one YAML file per song.

use std::path::{Path, PathBuf};

/// Values per waveform: enough for a wide bar, small to keep and send.
pub(crate) const POINTS: usize = 300;

/// Digits kept after the point: a bar is some hundred pixels tall at most.
const ROUND: f32 = 100.0;

/// The file of song `id`. A server's id is no trusted name: only letters, digits and `_-`
/// stay, the rest becomes `%XX`.
fn file(dir: &Path, id: &str) -> PathBuf {
    let mut name = String::with_capacity(id.len());
    for byte in id.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' => name.push(byte as char),
            _ => name.push_str(&format!("%{byte:02X}")),
        }
    }
    dir.join(format!("{name}.yaml"))
}

/// The kept values of song `id`; `None` if there are none or they are not `POINTS` long.
pub(crate) fn read(dir: &Path, id: &str) -> Option<Vec<f32>> {
    let text = std::fs::read_to_string(file(dir, id)).ok()?;
    let points: Vec<f32> = serde_norway::from_str(&text).ok()?;
    (points.len() == POINTS).then_some(points)
}

/// Keeps `points` for song `id`, rounded; without the folder they are just not kept.
pub(crate) fn write(dir: &Path, id: &str, points: &[f32]) -> Vec<f32> {
    let rounded: Vec<f32> = points.iter().map(|p| (p * ROUND).round() / ROUND).collect();
    if let Ok(text) = serde_norway::to_string(&rounded) {
        let _ = std::fs::write(file(dir, id), text);
    }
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
        let read = read(&dir, "../x");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(written[0], 0.12);
        assert_eq!(read, Some(written));
        assert_eq!(names.len(), 1, "the id stayed in the folder");
    }
}
