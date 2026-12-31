//! A file as stereo `f32` frames at the output rate.
//!
//! ```text
//!  file ─▶ symphonia (packets) ─▶ stereo (down- or up-mixed) ─▶ rubato (to output rate) ─▶ frames
//! ```
//! Beat analysis and waveform read a whole file at its own rate instead: [`each_block`].

use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known::CODEC_ID_AAC;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::RegisterableAudioDecoder;
use symphonia::core::errors::Error as Failure;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::{FORMAT_ID_OGG, FORMAT_ID_WAVE};
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use symphonia::core::units::Time;

use crate::Track;
use crate::fdk;
use crate::growing::{Gate, Growing, State, Tracked};
use crate::resample::Converter;
use crate::stream::{self, After, Dry, Flow, Opening as Ready, Ring, STREAM_LOST, Stream};

pub(crate) enum Step {
    More,
    End,
    /// A growing file has not got far enough: nothing was decoded, come back later.
    Wait,
    /// A stream's connection is through: open the decoder anew.
    Again,
}

/// A stream's decoder, if it can be opened.
pub(crate) enum Opening {
    Wait,
    Ready(Box<Decoder>),
    /// The stream ended and all of it was decoded.
    Over,
}

/// The stream connection a decoder reads.
struct Connection {
    supply: stream::Supply,
    /// The last packet did not decode.
    refused: bool,
}

pub(crate) struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Codec,
    track_id: u32,
    rate_in: u32,
    rate_out: u32,
    time_base: Option<symphonia::core::units::TimeBase>,
    converter: Option<Converter>,
    /// Stereo planes waiting for a full resampler chunk.
    pending: [Vec<f32>; 2],
    interleaved: Vec<f32>,
    /// Seconds before which decoded frames are dropped (a coarse seek lands early).
    skip_until: f64,
    /// A growing file, and how many bytes of it were read so far.
    growing: Option<(Growing, Arc<AtomicU64>)>,
    stream: Option<Connection>,
    /// How its channels are placed; only more than two care.
    speakers: Speakers,
    /// The file's channels, and codec and samples as [`format::described`] has them.
    channels: u16,
    coded: (&'static str, Samples),
    /// Seconds of the file, when the container says.
    pub(crate) length_s: Option<f64>,
}

fn open_file(
    path: &Path,
    read: Arc<AtomicU64>,
    growing: Option<Growing>,
) -> Result<Box<dyn FormatReader>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let file = Tracked::new(file, read, growing);
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    probe(Box::new(file), &hint)
}

fn probe(source: Box<dyn MediaSource>, hint: &Hint) -> Result<Box<dyn FormatReader>, String> {
    let stream = MediaSourceStream::new(source, Default::default());
    symphonia::default::get_probe()
        .probe(
            hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())
}

mod fold;
mod format;
mod wave;
use fold::stereo_planes;
use format::channel_count;
pub use format::{FileFormat, Samples};
use wave::Speakers;

/// SBR that the header does not announce (HE-AAC in ADTS) sits on a core this fast at most.
const SBR_CORE_MOST: u32 = 24_000;
/// The object types of an AudioSpecificConfig that begin with SBR: HE-AAC v1 and v2.
const SBR_OBJECTS: [u8; 2] = [5, 29];
const NEEDS_FDK: &str = "klang cannot decode this AAC (HE-AAC or more than two channels) \
                         without libfdk-aac.so.2, which is not installed";
const NO_LAYOUT: &str = "klang cannot decode this AAC: its header names no channel layout \
                         klang knows";

/// Who decodes a track.
enum Codec {
    Symphonia(Box<dyn AudioDecoder>),
    Fdk(Box<fdk::Aac>),
}

impl Codec {
    /// The packet's frames, and by how many they begin before its time.
    fn decode(&mut self, packet: &Packet) -> Result<(GenericAudioBufferRef<'_>, usize), Failure> {
        match self {
            Codec::Symphonia(decoder) => decoder.decode(packet).map(|decoded| (decoded, 0)),
            Codec::Fdk(decoder) => decoder.decode(&packet.data),
        }
    }

    /// What it held back to the end, once.
    fn tail(&mut self) -> Option<GenericAudioBufferRef<'_>> {
        match self {
            Codec::Symphonia(_) => None,
            Codec::Fdk(decoder) => decoder.tail(),
        }
    }
}

/// symphonia's own decoder, else libopus for Opus. AAC that may be more than symphonia
/// reads (it knows AAC-LC only) goes to libfdk-aac where that is installed.
fn audio_decoder(params: &AudioCodecParameters) -> Result<Codec, String> {
    let options = AudioDecoderOptions::default();
    let own = symphonia::default::get_codecs()
        .make_audio_decoder(params, &options)
        .ok();
    if params.codec != CODEC_ID_AAC {
        if let Some(own) = own {
            return Ok(Codec::Symphonia(own));
        }
        return symphonia_adapter_libopus::OpusDecoder::try_registry_new(params, &options)
            .map(Codec::Symphonia)
            .map_err(|e| e.to_string());
    }

    if misses_sbr(params, own.as_deref()) {
        fdk::note_missed_sbr();
    }

    // What symphonia reads at a faster core is AAC-LC and stays its own.
    let core = own.as_ref().and_then(|own| own.codec_params().sample_rate);
    if let Some(own) = own {
        if core.is_none_or(|rate| rate > SBR_CORE_MOST) {
            return Ok(Codec::Symphonia(own));
        }
        return Ok(match fdk_aac(params) {
            Some(Ok(fdk)) => Codec::Fdk(fdk),
            _ => Codec::Symphonia(own),
        });
    }
    match fdk_aac(params) {
        Some(opened) => opened.map(Codec::Fdk),
        None if fdk::installed() => Err(NO_LAYOUT.into()),
        None => Err(NEEDS_FDK.into()),
    }
}

/// HE-AAC. M4A: its header begins with SBR or appends it, or the container's rate is above
/// the core's the header names (22 050 in a 44 100 file). A header of AAC-LC at the
/// container's rate counts as that, though SBR may hide in the access units. ADTS says
/// nothing: a core as slow as SBR's.
fn may_want_sbr(params: &AudioCodecParameters) -> bool {
    let Some(header) = params.extra_data.as_deref() else {
        return params.sample_rate.is_some_and(|rate| rate <= SBR_CORE_MOST);
    };
    let begins = header.first();
    if begins.is_some_and(|first| SBR_OBJECTS.contains(&(first >> 3))) {
        return true;
    }
    let full = params.sample_rate;
    fdk::read_header(header)
        .is_some_and(|read| read.appends_sbr || full.is_some_and(|full| full > read.core_rate))
}

/// Whether such a track plays its core only, without a word.
fn misses_sbr(params: &AudioCodecParameters, own: Option<&dyn AudioDecoder>) -> bool {
    // A library without SBR; or none, where symphonia takes the track for AAC-LC (ADTS, or
    // M4A that does not begin with SBR). What it refuses fails and says why.
    let silent = !fdk::installed() && own.is_some();
    may_want_sbr(params) && (fdk::lacks_sbr() || silent)
}

/// None: not installed, or ADTS of a kind there is no configuration for.
fn fdk_aac(params: &AudioCodecParameters) -> Option<Result<Box<fdk::Aac>, String>> {
    let channels = params.channels.as_ref().map(|channels| channels.count());
    let built = || fdk::lc_config(params.sample_rate?, channels?);
    let opened = match &params.extra_data {
        Some(config) => fdk::Aac::open(config),
        None => fdk::Aac::open(&built()?),
    };
    opened.map(|opened| opened.map(Box::new))
}

/// The first audio track of an opened file, and a decoder for it.
struct AudioTrack {
    format: Box<dyn FormatReader>,
    decoder: Codec,
    track_id: u32,
    time_base: Option<symphonia::core::units::TimeBase>,
    num_frames: Option<u64>,
    sample_rate: Option<u32>,
    params: AudioCodecParameters,
}

fn open_track(
    path: &Path,
    read: Arc<AtomicU64>,
    growing: Option<Growing>,
) -> Result<AudioTrack, String> {
    audio_track(open_file(path, read, growing)?)
}

fn audio_track(format: Box<dyn FormatReader>) -> Result<AudioTrack, String> {
    let track = format
        .first_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let track_id = track.id;
    let time_base = track.time_base;
    let num_frames = track.num_frames;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .cloned()
        .ok_or("no audio parameters")?;
    let decoder = audio_decoder(&params)?;

    Ok(AudioTrack {
        format,
        decoder,
        track_id,
        time_base,
        num_frames,
        sample_rate: params.sample_rate,
        params,
    })
}

/// The decoded frames of one packet, at the file's own rate.
pub(crate) struct Block<'a> {
    pub(crate) interleaved: &'a [f32],
    pub(crate) channels: usize,
    pub(crate) rate: u32,
}

/// Hands each block of the file at `path` to `take`, until it breaks or the file ends.
/// Broken packets are skipped; any other failure ends the file there. Blocking.
pub(crate) fn each_block(
    path: &Path,
    mut take: impl FnMut(Block) -> ControlFlow<()>,
) -> Result<(), String> {
    let mut track = open_track(path, Default::default(), None)?;
    let mut interleaved = Vec::new();
    let mut give = |decoded: GenericAudioBufferRef| {
        interleaved.clear();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        take(Block {
            interleaved: &interleaved,
            channels: decoded.num_planes().max(1),
            rate: decoded.spec().rate(),
        })
    };
    while let Ok(Some(packet)) = track.format.next_packet() {
        if packet.track_id != track.track_id {
            continue;
        }
        let decoded = match track.decoder.decode(&packet) {
            Ok((decoded, _)) => decoded,
            Err(Failure::DecodeError(_)) => continue,
            Err(_) => break,
        };
        if give(decoded).is_break() {
            return Ok(());
        }
    }
    if let Some(tail) = track.decoder.tail() {
        let _ = give(tail);
    }
    Ok(())
}

impl Decoder {
    /// Like `open`, but a growing file that is not ready yet (or whose header is not all
    /// written) gives `None`: ask again later.
    pub(crate) fn try_open(
        path: &Path,
        rate_out: u32,
        start_s: f64,
        growing: Option<&Growing>,
    ) -> Result<Option<Decoder>, String> {
        if let Some(growing) = growing {
            match growing.before_open(start_s) {
                Gate::Wait => return Ok(None),
                Gate::Failed(why) => return Err(why),
                Gate::Go => {}
            }
        }
        let was_done = growing.is_none_or(|growing| growing.state() == State::Done);
        match Decoder::open(path, rate_out, start_s, growing.cloned()) {
            Ok(decoder) => Ok(Some(decoder)),
            // The header (cover art, tags) may reach past what is written: try again later.
            Err(_) if !was_done => {
                if let Some(growing) = growing {
                    growing.missed_open();
                }
                Ok(None)
            }
            Err(why) => Err(why),
        }
    }

    /// Opens `path` at `start_s` seconds, producing frames at `rate_out`.
    fn open(
        path: &Path,
        rate_out: u32,
        start_s: f64,
        growing: Option<Growing>,
    ) -> Result<Decoder, String> {
        let read = Arc::new(AtomicU64::new(0));
        let track = open_track(path, read.clone(), growing.clone())?;
        let mut decoder = Decoder::over(track, rate_out)?;
        decoder.growing = growing.map(|growing| (growing, read));
        if decoder.format.format_info().format == FORMAT_ID_WAVE {
            decoder.speakers = wave::speakers(path);
        }

        if start_s > 0.0 {
            let time = Time::try_from_secs_f64(start_s).unwrap_or_default();
            // A failed seek plays from the start rather than not at all.
            let _ = decoder.format.seek(
                SeekMode::Coarse,
                SeekTo::Time {
                    time,
                    track_id: Some(decoder.track_id),
                },
            );
            decoder.skip_until = start_s;
        }
        decoder.prime();
        Ok(decoder)
    }

    /// Opens the decoder of `track`: its file from `start_s`, or its stream's next connection.
    pub(crate) fn for_track(
        track: &Track,
        rate: u32,
        start_s: f64,
        (claim, from): (u64, stream::From),
        dry: Dry,
    ) -> Result<Opening, String> {
        if let Some(stream) = &track.stream {
            return Decoder::try_stream(stream, claim, from, dry, rate);
        }
        let opened = Decoder::try_open(&track.path, rate, start_s, track.growing.as_ref())?;
        Ok(opened.map_or(Opening::Wait, |decoder| Opening::Ready(Box::new(decoder))))
    }

    /// The next connection of `stream`, once enough of it is there.
    pub(crate) fn try_stream(
        stream: &Stream,
        claim: u64,
        from: stream::From,
        dry: Dry,
        rate_out: u32,
    ) -> Result<Opening, String> {
        let reader = match stream.open(claim, from, dry) {
            Ready::Wait => return Ok(Opening::Wait),
            Ready::Over => return Ok(Opening::Over),
            Ready::Failed(why) => return Err(why),
            Ready::Go(reader) => reader,
        };
        let (start, at) = (reader.start, reader.at);
        let (supply, hint) = (reader.supply(), reader.hint());
        let decoder = probe(Box::new(reader), &hint)
            .and_then(audio_track)
            .and_then(|track| Decoder::over(track, rate_out));

        match decoder {
            Ok(mut decoder) => {
                supply.opened();
                // A station's container may claim a length, e.g. of its first title.
                decoder.length_s = None;
                decoder.stream = Some(Connection {
                    supply,
                    refused: false,
                });
                decoder.prime();
                Ok(Opening::Ready(Box::new(decoder)))
            }
            Err(why) => match stream.missed(start, at, why) {
                Ready::Failed(why) => Err(why),
                _ => Ok(Opening::Wait),
            },
        }
    }

    /// The decoder of an opened track.
    fn over(track: AudioTrack, rate_out: u32) -> Result<Decoder, String> {
        let AudioTrack {
            format,
            decoder,
            track_id,
            time_base,
            num_frames,
            sample_rate,
            params,
        } = track;

        let rate_in = sample_rate.unwrap_or(rate_out);
        let length_s = num_frames.map(|frames| frames as f64 / f64::from(rate_in));

        let converter = converter(rate_in, rate_out)?;

        Ok(Decoder {
            format,
            decoder,
            track_id,
            rate_in,
            rate_out,
            time_base,
            converter,
            pending: [Vec::new(), Vec::new()],
            interleaved: Vec::new(),
            skip_until: 0.0,
            growing: None,
            stream: None,
            speakers: Speakers::Named,
            channels: channel_count(&params),
            coded: format::described(&params),
            length_s,
        })
    }

    /// The file's own rate; none while libfdk-aac has yet to decode a frame: the header
    /// may name half of it.
    pub(crate) fn file_rate(&self) -> Option<u32> {
        match &self.decoder {
            Codec::Fdk(decoder) if !decoder.started() => None,
            _ => Some(self.rate_in),
        }
    }

    /// The file's format; none until rate and channels are known.
    pub(crate) fn format(&self) -> Option<FileFormat> {
        let (codec, samples) = self.coded;
        let rate = self.file_rate()?;
        (self.channels > 0).then_some(FileFormat {
            codec,
            samples,
            channels: self.channels,
            rate,
        })
    }

    /// Whether what it decodes may go into the ring now: a file's always.
    pub(crate) fn flow(&mut self, ring: Ring) -> Flow {
        let stream = self.stream.as_mut();
        stream.map_or(Flow::Playing, |c| c.supply.flow(ring))
    }

    /// Whether the source has got far enough for the next packet.
    fn gate(&mut self) -> Gate {
        if let Some((growing, read)) = &self.growing {
            return growing.before_packet(read.load(Ordering::Acquire));
        }
        let failure = self.stream.as_ref().and_then(|c| c.supply.failure());
        failure.map_or(Gate::Go, Gate::Failed)
    }

    /// Decodes the next packet and appends its frames (interleaved stereo) to `out`.
    pub(crate) fn next(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        if self.superseded() {
            return self.flush(out);
        }
        match self.gate() {
            Gate::Wait => return Ok(Step::Wait),
            Gate::Failed(why) => return Err(why),
            Gate::Go => {}
        }
        let packet = match self.format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => return self.through(out),
            Err(e) => return self.no_packet(e, out),
        };
        if packet.track_id == self.track_id {
            self.keep(&packet)?;
            self.give(out)?;
        }
        Ok(Step::More)
    }

    /// Decodes `packet`; its frames wait in `pending`.
    fn keep(&mut self, packet: &Packet) -> Result<(), String> {
        let start = self.seconds(packet.pts.get());
        let (decoded, lead) = match self.decoder.decode(packet) {
            Ok(decoded) => decoded,
            // A stream's packet cut by dropped bytes may fail in any way (AAC: I/O,
            // unsupported): the next one is whole.
            Err(e) => return self.skip(e),
        };
        let rate = decoded.spec().rate();
        self.channels = decoded.num_planes() as u16;
        let start = start - lead as f64 / f64::from(rate);
        if let Some(connection) = &mut self.stream {
            connection.refused = false;
            let seconds = decoded.frames() as f64 / f64::from(rate);
            connection.supply.packet(packet.data.len(), seconds);
        }

        let skip = ((self.skip_until - start).max(0.0) * f64::from(rate)) as usize;
        stereo_planes(
            &decoded,
            self.speakers,
            &mut self.interleaved,
            skip,
            &mut self.pending,
        );
        self.follow(rate)
    }

    /// The decoder's own rate counts: SBR doubles the one the header names.
    fn follow(&mut self, rate: u32) -> Result<(), String> {
        if rate == self.rate_in {
            return Ok(());
        }
        self.rate_in = rate;
        self.converter = converter(rate, self.rate_out)?;
        Ok(())
    }

    /// libfdk-aac tells rate and channels with the first frame only, so that one is decoded
    /// at opening and waits in `pending`. A loading file needs far less stock for it than
    /// for playing; where even that is missing, the rate is told later
    /// ([`Decoder::file_rate`]).
    fn prime(&mut self) {
        if !matches!(self.decoder, Codec::Fdk(_)) {
            return;
        }
        while self.pending[0].is_empty() && matches!(self.first_gate(), Gate::Go) {
            // Nothing there, or a failure: the first `next` meets it again.
            let Ok(Some(packet)) = self.format.next_packet() else {
                return;
            };
            if packet.track_id == self.track_id && self.keep(&packet).is_err() {
                return;
            }
        }
    }

    /// [`Decoder::gate`] for the packet decoded at opening.
    fn first_gate(&mut self) -> Gate {
        match &self.growing {
            Some((growing, read)) => growing.before_first_packet(read.load(Ordering::Acquire)),
            None => self.gate(),
        }
    }

    fn seconds(&self, ticks: i64) -> f64 {
        let Some(base) = self.time_base else {
            return 0.0;
        };
        ticks as f64 * f64::from(base.numer.get()) / f64::from(base.denom.get())
    }

    /// What to do when the format gives an error instead of a packet.
    fn no_packet(&mut self, error: Failure, out: &mut Vec<f32>) -> Result<Step, String> {
        let stream = self.stream.is_some();
        match error {
            // Chained Ogg: a station starts a new logical stream with each title.
            Failure::ResetRequired if stream => self.chain(out),
            Failure::IoError(_) => self.through(out),
            // A false frame header behind a gap (AAC): the reader looks for the next one.
            Failure::DecodeError(_) | Failure::Unsupported(_) if stream => Ok(Step::More),
            // A station's broken connection is not the end of the station.
            _ if stream => self.through(out),
            error => Err(error.to_string()),
        }
    }

    /// A packet that does not decode: a file skips broken ones, a stream any.
    fn skip(&mut self, error: Failure) -> Result<(), String> {
        match (&mut self.stream, error) {
            (Some(connection), _) => connection.refused = true,
            (None, Failure::DecodeError(_)) => {}
            (None, error) => return Err(error.to_string()),
        }
        Ok(())
    }

    /// A newer deck reads the stream: this one is over.
    fn superseded(&self) -> bool {
        let stream = self.stream.as_ref();
        stream.is_some_and(|c| !c.supply.owned())
    }

    /// No more packets: the end, or a stream's next connection, or its thread is lost.
    fn through(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        let end = self.flush(out)?;
        let Some(c) = self.stream.as_ref().filter(|_| !self.superseded()) else {
            return Ok(end);
        };
        if c.supply.lost() {
            // Ogg has its header at a title's start only: no use to look for one here.
            // Nor where the packets are there and do not decode.
            if c.refused || self.format.format_info().format == FORMAT_ID_OGG {
                return Err(STREAM_LOST.into());
            }
        }
        match c.supply.after() {
            After::More => Ok(Step::Again),
            After::Nothing => Ok(end),
        }
    }

    /// The format goes on with a new track, perhaps of another codec or rate.
    fn chain(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        self.flush(out)?;
        if let Some(connection) = &mut self.stream {
            connection.supply.new_title();
        }
        let track = self
            .format
            .first_track(TrackType::Audio)
            .ok_or("no audio track")?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).cloned();
        let params = params.ok_or("no audio parameters")?;
        self.track_id = track.id;
        self.time_base = track.time_base;
        self.decoder = audio_decoder(&params)?;
        self.channels = channel_count(&params);
        self.coded = format::described(&params);

        let rate_out = self.rate_out;
        self.rate_in = params.sample_rate.unwrap_or(rate_out);
        self.pending.iter_mut().for_each(Vec::clear);
        self.converter = converter(self.rate_in, rate_out)?;
        Ok(Step::More)
    }

    /// The file is over: what the resampler still holds comes out.
    fn flush(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        if let Some(tail) = self.decoder.tail() {
            stereo_planes(
                &tail,
                self.speakers,
                &mut self.interleaved,
                0,
                &mut self.pending,
            );
        }
        // Also what was decoded at opening, of a file that ends there.
        self.give(out)?;
        if let Some(converter) = &mut self.converter {
            converter.finish(&mut self.pending, out)?;
        }
        Ok(Step::End)
    }

    /// Moves pending frames to `out`, through the resampler when the rates differ.
    fn give(&mut self, out: &mut Vec<f32>) -> Result<(), String> {
        if let Some(converter) = &mut self.converter {
            return converter.take(&mut self.pending, out);
        }
        interleave(&self.pending, out);
        self.pending.iter_mut().for_each(Vec::clear);
        Ok(())
    }
}

fn converter(rate_in: u32, rate_out: u32) -> Result<Option<Converter>, String> {
    if rate_in == rate_out {
        return Ok(None);
    }
    Converter::new(rate_in, rate_out).map(Some)
}

fn interleave(planes: &[impl AsRef<[f32]>], out: &mut Vec<f32>) {
    let (left, right) = (planes[0].as_ref(), planes[1].as_ref());
    out.reserve(left.len() * 2);
    for (l, r) in left.iter().zip(right) {
        out.push(*l);
        out.push(*r);
    }
}

#[cfg(test)]
mod aac_tests;
#[cfg(test)]
mod fold_tests;
#[cfg(test)]
mod wave_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testwav::tone_at;

    const HZ: f32 = 440.0;

    /// Bytes pushed out of a stream's buffer cut a packet anywhere: the decoder goes on
    /// behind the gap. Two files in a row, the gap in the first.
    #[test]
    fn a_stream_with_bytes_missing_plays_on() {
        const GAPS: usize = 40;
        let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata");
        let read = |name| std::fs::read(testdata.join(name)).unwrap();
        // Where the gap begins: behind what opening reads (Ogg: its first audio page).
        for (first, second, from, rate) in [
            ("a.mp3", "a.mp3", 24_000, 48_000),
            ("b.aac", "b.aac", 18_000, 44_100),
            ("a.ogg", "b.ogg", 7_400, 48_000),
            ("a.opus", "b.opus", 16_000, 48_000),
        ] {
            let (bytes, after) = (read(first), read(second));
            let mut failed = Vec::new();
            for gap in (0..GAPS).map(|n| 1 + n * 149) {
                let stream = Stream::new();
                stream.push(&bytes[..from]);
                stream.push(&bytes[from + gap..]);
                stream.push(&after);
                stream.ended();
                if let Err(why) = decode_stream(&stream, rate) {
                    failed.push((gap, why));
                }
            }
            let (count, one) = (failed.len(), failed.first());
            assert!(failed.is_empty(), "{first}: {count} of {GAPS}: {one:?}");
        }
    }

    /// Decodes `stream`, two files of 3 s, to its end.
    fn decode_stream(stream: &Stream, rate: u32) -> Result<(), String> {
        let from = stream::From::Start;
        let opened = Decoder::try_stream(stream, stream.claim(), from, Dry::Report, rate)?;
        let Opening::Ready(mut decoder) = opened else {
            return Err("not opened".into());
        };
        let mut out = Vec::new();
        while matches!(decoder.next(&mut out)?, Step::More) {}
        // The second file is heard, and some of the first.
        let frames = out.len() / 2;
        if frames < rate as usize * 7 / 2 {
            return Err(format!("only {frames} frames"));
        }
        Ok(())
    }

    #[test]
    fn another_rate_keeps_begin_and_length() {
        let dir = tempfile::tempdir().unwrap();
        let path = tone_at(dir.path(), "a", 1, HZ);
        for rate in [44_100, 96_000, 192_000, 8_000] {
            let mut decoder = Decoder::try_open(&path, rate, 0.0, None).unwrap().unwrap();
            let mut out = Vec::new();
            while matches!(decoder.next(&mut out).unwrap(), Step::More) {}

            assert_eq!(out.len() / 2, rate as usize, "frames at {rate} Hz");
            // Away from the edges, where the tone is cut hard.
            let off = (rate as usize / 10..rate as usize * 9 / 10)
                .map(|frame| {
                    let t = frame as f32 / rate as f32;
                    ((t * HZ * std::f32::consts::TAU).sin() * 0.25 - out[frame * 2]).abs()
                })
                .fold(0.0, f32::max);
            assert!(off < 0.005, "{off} off the tone at {rate} Hz");
        }
    }
}
