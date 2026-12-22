//! WAV files for tests: silence or a steady tone, 16-bit stereo at [`RATE`].

use std::path::{Path, PathBuf};

pub(crate) const RATE: u32 = 48_000;
const TONE_LEVEL: f32 = 0.25;

/// A fresh folder under the temp dir for one test.
pub(crate) fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `<dir>/<name>.wav`, a tone of `seconds` at `hz`: each track of a test its own pitch,
/// so [`heard`] can tell them apart in the mix.
pub(crate) fn tone_at(dir: &Path, name: &str, seconds: u32, hz: f32) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |frame| {
        let t = frame as f32 / RATE as f32;
        ((t * hz * std::f32::consts::TAU).sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16
    });
    path
}

/// `<dir>/<name>.wav`: a 440 Hz tone of `tone` seconds, then `silence` seconds.
pub(crate) fn tone_then_silence(dir: &Path, name: &str, tone: u32, silence: u32) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    let loud = RATE * tone;
    write(&path, tone + silence, |frame| match frame < loud {
        true => {
            let t = frame as f32 / RATE as f32;
            ((t * 440.0 * std::f32::consts::TAU).sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16
        }
        false => 0,
    });
    path
}

/// The amplitude of `hz` in the left channel of `samples` (interleaved, `channels`) from
/// frame `from` for `frames` frames: Goertzel, about 0.25 for a full tone of this file.
pub(crate) fn heard(samples: &[f32], channels: usize, hz: f32, from: usize, frames: usize) -> f32 {
    let coeff = 2.0 * (std::f32::consts::TAU * hz / RATE as f32).cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for frame in from..from + frames {
        let x = samples.get(frame * channels).copied().unwrap_or(0.0);
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    2.0 * power.max(0.0).sqrt() / frames as f32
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
