//! WAV files for tests: silence or a steady tone, 16-bit stereo at [`RATE`].

use std::path::{Path, PathBuf};

pub(crate) const RATE: u32 = 48_000;
/// A quiet A, loud enough to tell from silence.
const TONE_HZ: f32 = 440.0;
const TONE_LEVEL: f32 = 0.25;

/// A fresh folder under the temp dir for one test.
pub(crate) fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(crate) fn silent_wav(path: &Path, seconds: u32) {
    write(path, seconds, |_| 0);
}

/// `<dir>/<name>.wav`, a tone of `seconds`.
pub(crate) fn tone_wav(dir: &Path, name: &str, seconds: u32) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |frame| {
        let t = frame as f32 / RATE as f32;
        ((t * TONE_HZ * std::f32::consts::TAU).sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16
    });
    path
}

fn write(path: &Path, seconds: u32, sample: impl Fn(u32) -> i16) {
    let frames = RATE * seconds;
    let data = frames * 4;
    let mut bytes = Vec::with_capacity(44 + data as usize);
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
    for frame in 0..frames {
        let value = sample(frame).to_le_bytes();
        bytes.extend_from_slice(&value);
        bytes.extend_from_slice(&value);
    }
    std::fs::write(path, bytes).unwrap();
}
