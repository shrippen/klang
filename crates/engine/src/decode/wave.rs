//! Whether a WAV's header names its speakers. Where it does not, symphonia takes the first
//! bits of a mask (four channels: L, R, centre, LFE), so the usual layout is used instead.
//!
//! ```text
//!  "RIFF" len "WAVE" { id len body }*    fmt : tag, ..., [WAVE_FORMAT_EXTENSIBLE: mask at 20]
//! ```

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Who says where the speakers stand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Speakers {
    /// The decoder's layout is the file's.
    Named,
    /// The header names none.
    Usual,
}

const EXTENSIBLE: u16 = 0xfffe;
/// `fmt ` up to and with `dwChannelMask`.
const MASK_END: usize = 24;

/// For a file symphonia read as WAV. Unreadable: the decoder's layout stays.
pub(super) fn speakers(path: &Path) -> Speakers {
    File::open(path)
        .ok()
        .and_then(|file| scan(file).ok())
        .unwrap_or(Speakers::Named)
}

fn scan(mut file: File) -> std::io::Result<Speakers> {
    // "RIFF", its length, "WAVE".
    file.seek(SeekFrom::Start(12))?;
    loop {
        let mut head = [0; 8];
        file.read_exact(&mut head)?;
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        if &head[..4] != b"fmt " {
            // Chunks are padded to even lengths.
            file.seek(SeekFrom::Current(i64::from(length) + i64::from(length % 2)))?;
            continue;
        }

        let mut fmt = [0; MASK_END];
        let have = MASK_END.min(length as usize);
        file.read_exact(&mut fmt[..have])?;
        let tag = u16::from_le_bytes([fmt[0], fmt[1]]);
        let mask = u32::from_le_bytes([fmt[20], fmt[21], fmt[22], fmt[23]]);
        return Ok(match tag == EXTENSIBLE && mask != 0 {
            true => Speakers::Named,
            false => Speakers::Usual,
        });
    }
}
