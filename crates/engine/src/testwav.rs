//! WAV files for tests: silence or a steady tone, 16-bit stereo at [`RATE`]; and mono
//! IMA ADPCM, whose packets can be broken.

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
    tone_from(dir, name, seconds, hz, 0)
}

/// `tone_at`, going on from the tone's frame `from`.
pub(crate) fn tone_from(dir: &Path, name: &str, seconds: u32, hz: f32, from: u32) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |frame| {
        let t = f64::from(from + frame) / f64::from(RATE);
        let turn = (t * f64::from(hz)).fract() as f32 * std::f32::consts::TAU;
        (turn.sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16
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

/// Frames of one block of [`adpcm`]; large enough that a packet holds only one.
pub(crate) const ADPCM_FRAMES: usize = 2049;
/// Its bytes: a 4-byte preamble, then two frames per byte.
const ADPCM_BLOCK: usize = 4 + (ADPCM_FRAMES - 1) / 2;
/// The preamble allows step indices up to 88; a block above that does not decode.
const BAD_STEP: u8 = 89;

/// `<dir>/<name>.wav`: mono IMA ADPCM, one noisy block per entry of `blocks` (its seed);
/// `None` is a broken block.
pub(crate) fn adpcm(dir: &Path, name: &str, blocks: &[Option<u8>]) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    let data = (blocks.len() * ADPCM_BLOCK) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(40 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&20u32.to_le_bytes());
    bytes.extend_from_slice(&0x11u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE / 2).to_le_bytes());
    bytes.extend_from_slice(&(ADPCM_BLOCK as u16).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&(ADPCM_FRAMES as u16).to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for block in blocks {
        let step = if block.is_some() { 40 } else { BAD_STEP };
        let seed = block.unwrap_or_default();
        bytes.extend_from_slice(&[0, 0, step, 0]);
        bytes.extend((4..ADPCM_BLOCK).map(|i| (i as u8).wrapping_mul(37) ^ seed));
    }
    std::fs::write(path.as_path(), bytes).unwrap();
    path
}

/// `<dir>/<name>.wav`: `frames` frames at `rate`, a tone at `hz`.
pub(crate) fn tone_rated(dir: &Path, name: &str, frames: u32, rate: u32, hz: f32) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write_at(&path, frames, rate, |frame| {
        let t = f64::from(frame) / f64::from(rate);
        let turn = (t * f64::from(hz)).fract() as f32 * std::f32::consts::TAU;
        (turn.sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16
    });
    path
}

fn write(path: &Path, seconds: u32, sample: impl Fn(u32) -> i16) {
    write_at(path, RATE * seconds, RATE, sample);
}

fn write_at(path: &Path, frames: u32, rate: u32, sample: impl Fn(u32) -> i16) {
    let data = frames * 4;
    let mut bytes = Vec::with_capacity(44 + data as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 4).to_le_bytes());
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
