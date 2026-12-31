//! WAV files for tests: silence or a steady tone, 16-bit stereo at [`RATE`]; and mono
//! IMA ADPCM, whose packets can be broken.

use std::path::{Path, PathBuf};

pub(crate) const RATE: u32 = 48_000;
const TONE_LEVEL: f32 = 0.25;
/// Bytes of a WAV header as written here.
const HEADER_BYTES: usize = 44;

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

/// `<dir>/<name>.wav`: its own tone on each side, `left` and `right`, and `between`
/// on both in opposite phase (ambience to an upmix), each as loud as [`tone_at`]'s.
pub(crate) fn tone_apart(
    dir: &Path,
    name: &str,
    seconds: u32,
    left: f32,
    right: f32,
    between: f32,
) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |_| 0);
    let mut bytes = std::fs::read(&path).unwrap();
    let frames = bytes[HEADER_BYTES..].as_chunks_mut::<4>().0;
    for (frame, pair) in frames.iter_mut().enumerate() {
        let at = |hz: f32| {
            let t = frame as f64 / f64::from(RATE);
            let turn = (t * f64::from(hz)).fract() as f32 * std::f32::consts::TAU;
            turn.sin() * TONE_LEVEL
        };
        let both = at(between);
        let sides = [at(left) + both, at(right) - both];
        for (sample, level) in pair.as_chunks_mut::<2>().0.iter_mut().zip(sides) {
            *sample = ((level * f32::from(i16::MAX)) as i16).to_le_bytes();
        }
    }
    std::fs::write(&path, bytes).unwrap();
    path
}

/// `<dir>/<name>.wav`: noise that falls off towards the treble as music does, half of it
/// the same on both sides, half each side's own.
pub(crate) fn music(dir: &Path, name: &str, seconds: u32) -> PathBuf {
    /// Of the one-pole filter: from about 500 Hz on it falls.
    const DARK: f32 = 0.06;
    const LOUD: f32 = 0.6;
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |_| 0);
    let mut bytes = std::fs::read(&path).unwrap();
    let mut seed = 1u32;
    let mut noise = || {
        // Xorshift: the same noise on every run.
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mut held = [0.0f32; 2];
    for frame in bytes[HEADER_BYTES..].as_chunks_mut::<4>().0 {
        let both = noise();
        for (sample, held) in frame.as_chunks_mut::<2>().0.iter_mut().zip(&mut held) {
            *held += ((both + noise()) / 2.0 - *held) * DARK;
            *sample = ((*held * LOUD * f32::from(i16::MAX)) as i16).to_le_bytes();
        }
    }
    std::fs::write(&path, bytes).unwrap();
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

/// Seconds a click of [`clicks`] lasts.
pub(crate) const CLICK_S: f64 = 0.003;

/// `<dir>/<name>.wav`: short bursts of 1 kHz around each of `at` (seconds), on one side
/// only (0 left, 1 right), so two songs' beats are told apart in the mix.
pub(crate) fn clicks(dir: &Path, name: &str, seconds: u32, side: usize, at: &[f64]) -> PathBuf {
    let path = dir.join(format!("{name}.wav"));
    write(&path, seconds, |_| 0);
    let mut bytes = std::fs::read(&path).unwrap();
    let frames = bytes[HEADER_BYTES..].as_chunks_mut::<4>().0;
    let half = CLICK_S / 2.0;
    for &centre in at {
        let from = ((centre - half) * f64::from(RATE)).round() as usize;
        let to = ((centre + half) * f64::from(RATE)).round() as usize;
        for (frame, pair) in frames.iter_mut().enumerate().take(to).skip(from) {
            let t = frame as f64 / f64::from(RATE) - centre;
            let hann = (std::f64::consts::PI * t / CLICK_S).cos().powi(2);
            let level = (std::f64::consts::TAU * 1000.0 * t).cos() * hann * 0.5;
            let sample = ((level * f64::from(i16::MAX)) as i16).to_le_bytes();
            pair[side * 2..][..2].copy_from_slice(&sample);
        }
    }
    std::fs::write(&path, bytes).unwrap();
    path
}

/// Writes a tone at `hz` over one side of a file of [`clicks`].
pub(crate) fn tone_into(path: &Path, side: usize, hz: f32) {
    let mut bytes = std::fs::read(path).unwrap();
    let frames = bytes[HEADER_BYTES..].as_chunks_mut::<4>().0;
    for (frame, pair) in frames.iter_mut().enumerate() {
        let t = frame as f64 / f64::from(RATE);
        let turn = (t * f64::from(hz)).fract() as f32 * std::f32::consts::TAU;
        let sample = ((turn.sin() * TONE_LEVEL * f32::from(i16::MAX)) as i16).to_le_bytes();
        pair[side * 2..][..2].copy_from_slice(&sample);
    }
    std::fs::write(path, bytes).unwrap();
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
