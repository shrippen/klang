//! The way of what is heard, and whether it arrives unchanged: one decision, from facts
//! alone.
//!
//! ```text
//!  file ─▶ transfer ─▶ klang (decode, mix, chain, volume) ─▶ output
//!                  each step that alters a value names its [`Change`]
//! ```
//! klang promises only what it does itself: what a sound server does with a shared output,
//! and a card with its own mixer, it does not know.

use klang_dsp::makeup::makeup_db;
use klang_dsp::settings::Crossfeed;
use klang_dsp::{DspSettings, Layout};
use klang_engine::{FileFormat, Format, Opened, Samples, Sharing, Signal};
use klang_navidrome::{Codec, Delivery, Song};

use crate::settings::{Transcode, TransferFormat};

/// Bits a whole number may have and still be exact in the mix's `f32`.
const EXACT_BITS: u32 = 24;
const STEREO: u16 = 2;

/// What is heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A song of the library.
    Song,
    /// An internet radio's stream.
    Radio,
    /// A mode's own scene or ambience: sounds klang mixes.
    Mode,
}

/// Why what arrives at the output is not what the file holds, in the order of the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The server converts the file, or sent another one than it lists.
    Transcoded,
    /// The file's depth or codec is not known: nothing to promise.
    Unknown,
    Mode,
    /// Mono put on both sides, or more channels folded to stereo.
    Channels,
    /// Finer than the mix computes with.
    Precision,
    Resampled,
    /// Read between decoded frames: after a new output rate, or a mix that had no stretcher.
    Interpolated,
    Tempo,
    /// Moved in pitch for a mix, or on its way back.
    Pitch,
    /// A transition, or another sound beside it.
    Mixing,
    ReplayGain,
    /// Its level is not full: it fades or glides.
    Fading,
    Preamp,
    /// The correction of the headphones, its preamp with it.
    HeadphoneCurve,
    Equalizer,
    Width,
    Crossfeed,
    /// Heard from two speakers that stand in the room while the head turns.
    Room,
    Compressor,
    /// Klangzauber's sound over it.
    Magic,
    Upmix,
    /// It turned peaks of this song down.
    Limiter,
    Volume,
    SleepTimer,
    /// Beside other programs, through the sound server.
    Shared,
    /// A 16-bit output gets dither noise.
    Dither,
    /// Floating point values rounded to the output's whole numbers.
    Rounded,
}

/// The way of what is heard.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundPath {
    pub origin: Origin,
    /// The file as it arrived and was decoded.
    pub file: FileFormat,
    /// How the server was asked to send it.
    pub transfer: Transcode,
    /// Master volume, 1 = full.
    pub volume: f32,
    /// The ReplayGain correction heard, linear.
    pub correction: f32,
    /// What the headphones' curve is made up for, in dB; 0 where none is heard.
    pub curve_makeup: f32,
    /// Empty: the file's values arrive (lossy: the decoder's).
    pub changes: Vec<Change>,
}

/// What the decision is made of.
pub(crate) struct Facts<'a> {
    pub(crate) origin: Origin,
    pub(crate) signal: Signal,
    /// The song as the server lists it.
    pub(crate) song: Option<&'a Song>,
    pub(crate) delivery: Delivery,
    pub(crate) dsp: &'a DspSettings,
    /// The master volume as set.
    pub(crate) volume: f32,
    /// The share of it the sleep timer leaves.
    pub(crate) hush: f32,
    pub(crate) layout: Layout,
    pub(crate) output: &'a Opened,
}

/// The way of `facts`, with every reason it changes something.
pub(crate) fn sound_path(facts: &Facts) -> SoundPath {
    let signal = facts.signal;
    let mut changes = Vec::new();

    source(facts, &mut changes);
    mixed(facts, &mut changes);
    chain(facts, &mut changes);
    add(&mut changes, signal.limited, Change::Limiter);
    gain(facts, &mut changes);
    output(signal.file.samples, facts.output, &mut changes);

    SoundPath {
        origin: facts.origin,
        file: signal.file,
        transfer: transfer(facts.delivery),
        volume: facts.volume,
        correction: signal.correction,
        curve_makeup: makeup_db(facts.dsp, signal.rate),
        changes,
    }
}

fn add(changes: &mut Vec<Change>, holds: bool, change: Change) {
    if holds {
        changes.push(change);
    }
}

/// The file and how it came.
fn source(facts: &Facts, changes: &mut Vec<Change>) {
    let file = facts.signal.file;
    let listed = facts.song.filter(|_| facts.origin == Origin::Song);
    let converted =
        facts.delivery != Delivery::Original || listed.is_some_and(|song| differs(song, file));
    add(changes, converted, Change::Transcoded);
    add(changes, file.samples == Samples::Unknown, Change::Unknown);
    add(changes, facts.origin == Origin::Mode, Change::Mode);
}

/// Decoding and mixing.
fn mixed(facts: &Facts, changes: &mut Vec<Change>) {
    let signal = facts.signal;
    let file = signal.file;
    let fine = match file.samples {
        Samples::Int(bits) => bits > EXACT_BITS,
        Samples::Float(bits) => bits > 32,
        Samples::Lossy | Samples::Unknown => false,
    };
    let resampled = file.rate != signal.rate || signal.rate != facts.output.rate;

    add(changes, file.channels != STEREO, Change::Channels);
    add(changes, fine, Change::Precision);
    add(changes, resampled, Change::Resampled);
    add(changes, signal.between, Change::Interpolated);
    add(changes, signal.stretched, Change::Tempo);
    add(changes, signal.pitched, Change::Pitch);
    add(changes, signal.joined, Change::Mixing);
    add(changes, signal.correction != 1.0, Change::ReplayGain);
    add(changes, signal.level != 1.0, Change::Fading);
}

/// The sound settings (`klang_dsp::Chain`), in its order.
fn chain(facts: &Facts, changes: &mut Vec<Change>) {
    let dsp = facts.dsp;
    let eq = dsp.eq.enabled && !dsp.eq.bands.is_empty();
    // The speakers in the room reach both ears by themselves: no crossfeed beside them.
    let room = facts.signal.room;
    let crossfed = !room && dsp.crossfeed_heard() != Crossfeed::Off;
    let (curve, curve_db) = dsp.curve_heard();
    let curved = curve_db != 0.0 || (curve.enabled && !curve.bands.is_empty());
    add(changes, dsp.preamp_db != 0.0, Change::Preamp);
    add(changes, curved, Change::HeadphoneCurve);
    add(changes, eq, Change::Equalizer);
    add(changes, dsp.width != 1.0, Change::Width);
    add(changes, crossfed, Change::Crossfeed);
    add(changes, room, Change::Room);
    add(changes, dsp.compressor.enabled, Change::Compressor);
    add(changes, dsp.magic.on(), Change::Magic);
    add(changes, facts.layout != Layout::Stereo, Change::Upmix);
}

fn gain(facts: &Facts, changes: &mut Vec<Change>) {
    add(changes, facts.volume != 1.0, Change::Volume);
    add(changes, facts.hush != 1.0, Change::SleepTimer);
}

/// Into the card: see `klang_engine`'s conversions. A lossy decoder's values are its own
/// rounding: to 24 bits or more they count as the decoder's.
fn output(samples: Samples, open: &Opened, changes: &mut Vec<Change>) {
    if open.sharing == Sharing::Shared {
        changes.push(Change::Shared);
        return;
    }
    let whole = matches!(open.format, Format::I32 | Format::I24);
    add(changes, open.format == Format::I16, Change::Dither);
    add(
        changes,
        whole && matches!(samples, Samples::Float(_)),
        Change::Rounded,
    );
}

fn transfer(delivery: Delivery) -> Transcode {
    match delivery {
        Delivery::Original => Transcode::default(),
        Delivery::Transcoded { codec, max_kbps } => Transcode {
            format: match codec {
                Codec::Opus => TransferFormat::Opus,
                Codec::Mp3 => TransferFormat::Mp3,
            },
            kbps: max_kbps,
        },
    }
}

/// The codecs a file of this ending may hold; empty: an ending klang says nothing about.
fn codecs(suffix: &str) -> &'static [&'static str] {
    match suffix.to_ascii_lowercase().as_str() {
        "flac" => &["FLAC"],
        "wav" | "aif" | "aiff" => &["PCM"],
        "mp3" => &["MP3"],
        "opus" => &["Opus"],
        "aac" => &["AAC"],
        "m4a" | "mp4" => &["AAC", "ALAC"],
        "ogg" | "oga" => &["Vorbis", "Opus", "FLAC"],
        _ => &[],
    }
}

/// Whether what arrived is not the file the server lists: it may convert unasked.
fn differs(song: &Song, file: FileFormat) -> bool {
    let expected = codecs(&song.suffix);
    if !expected.is_empty() && !expected.contains(&file.codec) {
        return true;
    }
    // A lossy codec's rate and depth are the decoder's matter.
    let Samples::Int(bits) = file.samples else {
        return false;
    };
    let other = |listed: Option<u32>, found: u32| listed.is_some_and(|one| one != found);
    other(song.bit_depth, bits)
        || other(song.sampling_rate, file.rate)
        || other(song.channels, u32::from(file.channels))
}

#[cfg(test)]
mod tests;
