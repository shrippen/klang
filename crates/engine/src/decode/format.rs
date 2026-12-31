//! What a file holds, as the decoder found it: the server's words about it may be another
//! file's (converted on the way).

use symphonia::core::codecs::audio::well_known::{
    CODEC_ID_AAC, CODEC_ID_ALAC, CODEC_ID_FLAC, CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3,
    CODEC_ID_OPUS, CODEC_ID_PCM_ALAW, CODEC_ID_PCM_F32BE_PLANAR, CODEC_ID_PCM_F32LE,
    CODEC_ID_PCM_F64BE_PLANAR, CODEC_ID_PCM_F64LE, CODEC_ID_PCM_MULAW, CODEC_ID_PCM_S32LE,
    CODEC_ID_PCM_U8_PLANAR, CODEC_ID_VORBIS,
};
use symphonia::core::codecs::audio::{AudioCodecId, AudioCodecParameters};

/// How a file stores a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Samples {
    /// Lossless whole numbers of so many bits.
    Int(u32),
    /// Lossless floating point of so many bits.
    Float(u32),
    /// Coded with loss: what the decoder says is the music.
    Lossy,
    /// A codec or depth klang cannot name.
    #[default]
    Unknown,
}

/// A file's audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FileFormat {
    /// E.g. "FLAC"; "" for one klang has no name for.
    pub codec: &'static str,
    pub samples: Samples,
    pub channels: u16,
    /// Hz, as decoded (HE-AAC's full rate, not its core's).
    pub rate: u32,
}

/// The codecs coded with loss, by name.
const LOSSY: [(AudioCodecId, &str); 8] = [
    (CODEC_ID_MP1, "MP1"),
    (CODEC_ID_MP2, "MP2"),
    (CODEC_ID_MP3, "MP3"),
    (CODEC_ID_AAC, "AAC"),
    (CODEC_ID_VORBIS, "Vorbis"),
    (CODEC_ID_OPUS, "Opus"),
    (CODEC_ID_PCM_ALAW, "A-law"),
    (CODEC_ID_PCM_MULAW, "µ-law"),
];

/// An atom wrapping the ALAC cookie: its length, and where its name stands.
const ATOM_LEN: usize = 12;
const ATOM_NAME: std::ops::Range<usize> = 4..8;
/// ALACSpecificConfig: its length, and the byte of its bit depth.
const CONFIG_LEN: usize = 24;
const DEPTH_AT: usize = 5;

/// The channels the header names; 0 where only a decoded packet tells.
pub(super) fn channel_count(params: &AudioCodecParameters) -> u16 {
    let channels = params.channels.as_ref().map(|channels| channels.count());
    channels.unwrap_or(0) as u16
}

/// ALAC's depth, which symphonia leaves to the magic cookie: its ALACSpecificConfig holds
/// it in byte 5. A CAF may wrap that in two atoms:
///
/// ```text
///   [size "frma" "alac"] [size "alac" flags] [frameLength:4 version:1 bitDepth:1 …]
/// ```
fn alac_depth(cookie: Option<&[u8]>) -> Samples {
    let mut config = cookie.unwrap_or_default();
    for name in [b"frma", b"alac"] {
        if config.get(ATOM_NAME) == Some(name.as_slice()) {
            config = config.get(ATOM_LEN..).unwrap_or_default();
        }
    }

    match (config.len() >= CONFIG_LEN).then(|| u32::from(config[DEPTH_AT])) {
        Some(bits @ (16 | 20 | 24 | 32)) => Samples::Int(bits),
        _ => Samples::Unknown,
    }
}

/// The codec's name and how it stores samples.
pub(super) fn described(params: &AudioCodecParameters) -> (&'static str, Samples) {
    let id = params.codec;
    if let Some(&(_, name)) = LOSSY.iter().find(|(lossy, _)| *lossy == id) {
        return (name, Samples::Lossy);
    }

    let whole = params
        .bits_per_sample
        .map_or(Samples::Unknown, Samples::Int);
    let within = |from: AudioCodecId, to: AudioCodecId| (from..=to).contains(&id);
    match id {
        CODEC_ID_FLAC => ("FLAC", whole),
        CODEC_ID_ALAC => ("ALAC", alac_depth(params.extra_data.as_deref())),
        _ if within(CODEC_ID_PCM_S32LE, CODEC_ID_PCM_U8_PLANAR) => ("PCM", whole),
        _ if within(CODEC_ID_PCM_F32LE, CODEC_ID_PCM_F32BE_PLANAR) => ("PCM", Samples::Float(32)),
        _ if within(CODEC_ID_PCM_F64LE, CODEC_ID_PCM_F64BE_PLANAR) => ("PCM", Samples::Float(64)),
        _ => ("", Samples::Unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(depth: u8) -> Vec<u8> {
        let mut config = vec![0; CONFIG_LEN];
        config[DEPTH_AT] = depth;
        config
    }

    /// The old form of a CAF's cookie, and what is too short or no depth.
    #[test]
    fn the_alac_cookie_is_read_behind_its_atoms() {
        let mut wrapped = b"\0\0\0\x0cfrmaalac\0\0\0\x24alac\0\0\0\0".to_vec();
        wrapped.extend(config(20));
        assert_eq!(alac_depth(Some(&wrapped)), Samples::Int(20));

        for broken in [
            &config(0)[..],
            &config(17),
            &config(16)[..23],
            b"\0\0\0\x0cfrma",
        ] {
            assert_eq!(alac_depth(Some(broken)), Samples::Unknown, "{broken:?}");
        }
        assert_eq!(alac_depth(None), Samples::Unknown);
    }
}
