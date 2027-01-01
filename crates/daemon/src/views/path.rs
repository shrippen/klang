//! The sound path as the window reads it.

use klang_player::{Change, FileFormat, Origin, Samples, SoundPath, TransferFormat};
use serde_json::{Value, json};

/// {origin: "song" | "radio" | "mode", file: {codec, samples: "int" | "float" | "lossy" |
/// "unknown", bits (null unless lossless), channels, rate},
/// transfer: {format: "original" | "opus" | "mp3", kbps}, volume (1 = full),
/// levelDb (the ReplayGain heard), curveMakeupDb (what the headphones' curve is made up for), changes: [name]}: `changes` empty means unchanged.
pub(super) fn path(path: &SoundPath) -> Value {
    let origin = match path.origin {
        Origin::Song => "song",
        Origin::Radio => "radio",
        Origin::Mode => "mode",
    };
    let format = match path.transfer.format {
        TransferFormat::Original => "original",
        TransferFormat::Opus => "opus",
        TransferFormat::Mp3 => "mp3",
    };
    json!({
        "origin": origin,
        "file": file(path.file),
        "transfer": {"format": format, "kbps": path.transfer.kbps},
        "volume": path.volume,
        "levelDb": level_db(path.correction),
        "curveMakeupDb": path.curve_makeup,
        "changes": path.changes.iter().copied().map(change).collect::<Vec<_>>(),
    })
}

fn level_db(correction: f32) -> f32 {
    20.0 * correction.log10()
}

fn file(file: FileFormat) -> Value {
    let (samples, bits) = match file.samples {
        Samples::Int(bits) => ("int", Some(bits)),
        Samples::Float(bits) => ("float", Some(bits)),
        Samples::Lossy => ("lossy", None),
        Samples::Unknown => ("unknown", None),
    };
    json!({"codec": file.codec, "samples": samples, "bits": bits,
        "channels": file.channels, "rate": file.rate})
}

/// The names `signalpath.js` has words for.
const NAMES: [(Change, &str); 27] = [
    (Change::Transcoded, "transcoded"),
    (Change::Unknown, "unknown"),
    (Change::Mode, "mode"),
    (Change::Channels, "channels"),
    (Change::Precision, "precision"),
    (Change::Resampled, "resampled"),
    (Change::Interpolated, "interpolated"),
    (Change::Tempo, "tempo"),
    (Change::Pitch, "pitch"),
    (Change::Mixing, "mixing"),
    (Change::ReplayGain, "replaygain"),
    (Change::Fading, "fading"),
    (Change::Preamp, "preamp"),
    (Change::HeadphoneCurve, "headphone-curve"),
    (Change::Equalizer, "equalizer"),
    (Change::Width, "width"),
    (Change::Crossfeed, "crossfeed"),
    (Change::Room, "room"),
    (Change::Compressor, "compressor"),
    (Change::Magic, "magic"),
    (Change::Upmix, "upmix"),
    (Change::Limiter, "limiter"),
    (Change::Volume, "volume"),
    (Change::SleepTimer, "sleep"),
    (Change::Shared, "shared"),
    (Change::Dither, "dither"),
    (Change::Rounded, "rounded"),
];

fn change(change: Change) -> &'static str {
    let named = NAMES.iter().find(|(one, _)| *one == change);
    named.map_or("unknown", |(_, name)| name)
}
