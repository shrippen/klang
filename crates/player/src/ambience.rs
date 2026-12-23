//! A mode's ambience as a file the engine plays: rendered once into the cache folder
//! `ambience/<mode>.wav`.

use std::path::{Path, PathBuf};

use klang_dsp::ambience::Loop;

const FOLDER: &str = "ambience";
/// The WAV header's bytes, and what a sample takes.
const HEADER: u32 = 44;
const BITS: u16 = 16;
const SAMPLE: u16 = BITS / 8;
const CHANNELS: u16 = 2;
/// The format tag of plain PCM, and the size of its `fmt ` chunk.
const PCM: u16 = 1;
const FORMAT_SIZE: u32 = 16;

/// Whether a file there is used or made anew.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kept {
    Use,
    /// It would not play.
    Renew,
}

/// The file of the mode's sound below `cache`, rendered now if it is not there.
pub(crate) fn file(cache: &Path, mode: &str, kept: Kept) -> Result<PathBuf, String> {
    let dir = cache.join(FOLDER);
    let path = dir.join(format!("{mode}.wav"));
    if kept == Kept::Use && path.is_file() {
        return Ok(path);
    }

    let sound = klang_dsp::ambience::render(mode).ok_or("no ambience of that name")?;
    // Under another name until it is whole, so no half file is ever found.
    let part = dir.join(format!("{mode}.wav.{}", std::process::id()));
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&part, wav(&sound)))
        .and_then(|()| std::fs::rename(&part, &path))
        .map_err(|why| why.to_string())?;
    Ok(path)
}

/// 16 bit stereo PCM.
fn wav(sound: &Loop) -> Vec<u8> {
    let block = CHANNELS * SAMPLE;
    let data = sound.frames.len() as u32 * u32::from(block);
    let mut out = Vec::with_capacity((HEADER + data) as usize);

    out.extend(b"RIFF");
    out.extend((HEADER - 8 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(FORMAT_SIZE.to_le_bytes());
    out.extend(PCM.to_le_bytes());
    out.extend(CHANNELS.to_le_bytes());
    out.extend(sound.rate.to_le_bytes());
    out.extend((sound.rate * u32::from(block)).to_le_bytes());
    out.extend(block.to_le_bytes());
    out.extend(BITS.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());

    for sample in sound.frames.iter().flatten() {
        let level = sample.clamp(-1.0, 1.0) * f32::from(i16::MAX);
        out.extend((level as i16).to_le_bytes());
    }
    out
}
