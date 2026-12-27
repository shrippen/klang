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
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::RegisterableAudioDecoder;
use symphonia::core::errors::Error as Failure;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::FORMAT_ID_OGG;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;

use crate::Track;
use crate::growing::{Gate, Growing, State, Tracked};
use crate::resample::Converter;
use crate::stream::{self, After, Dry, Opening as Ready, STREAM_LOST, Stream};

/// Centre and surrounds go into each side at -3 dB when a file has more than two channels.
const SIDE_SHARE: f32 = std::f32::consts::FRAC_1_SQRT_2;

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

/// The stream a decoder reads one connection of.
struct Connection {
    stream: Stream,
    start: u64,
    starved: bool,
    /// The last packet did not decode.
    refused: bool,
    claim: u64,
    meter: Arc<stream::Meter>,
    dry: Dry,
}

pub(crate) struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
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

/// symphonia's own decoder, else libopus for Opus.
fn audio_decoder(
    params: &symphonia::core::codecs::audio::AudioCodecParameters,
) -> Result<Box<dyn AudioDecoder>, String> {
    let options = AudioDecoderOptions::default();
    if let Ok(decoder) = symphonia::default::get_codecs().make_audio_decoder(params, &options) {
        return Ok(decoder);
    }
    symphonia_adapter_libopus::OpusDecoder::try_registry_new(params, &options)
        .map_err(|e| e.to_string())
}

/// The first audio track of an opened file, and a decoder for it.
struct AudioTrack {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<symphonia::core::units::TimeBase>,
    num_frames: Option<u64>,
    sample_rate: Option<u32>,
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
    while let Ok(Some(packet)) = track.format.next_packet() {
        if packet.track_id != track.track_id {
            continue;
        }
        let decoded = match track.decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Failure::DecodeError(_)) => continue,
            Err(_) => break,
        };

        interleaved.clear();
        decoded.copy_to_vec_interleaved(&mut interleaved);
        let block = Block {
            interleaved: &interleaved,
            channels: decoded.num_planes().max(1),
            rate: decoded.spec().rate(),
        };
        if take(block).is_break() {
            break;
        }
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
        let reader = match stream.open(claim, from, dry.clone()) {
            Ready::Wait => return Ok(Opening::Wait),
            Ready::Over => return Ok(Opening::Over),
            Ready::Failed(why) => return Err(why),
            Ready::Go(reader) => reader,
        };
        let (start, at) = (reader.start, reader.at);
        let (meter, hint) = (reader.meter(), reader.hint());
        let decoder = probe(Box::new(reader), &hint)
            .and_then(audio_track)
            .and_then(|track| Decoder::over(track, rate_out));

        match decoder {
            Ok(mut decoder) => {
                meter.opened();
                // A station's container may claim a length, e.g. of its first title.
                decoder.length_s = None;
                decoder.stream = Some(Connection {
                    stream: stream.clone(),
                    start,
                    starved: false,
                    refused: false,
                    claim,
                    meter,
                    dry,
                });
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
            length_s,
        })
    }

    /// The file's own rate.
    pub(crate) fn file_rate(&self) -> u32 {
        self.rate_in
    }

    /// The deck has played all that was decoded: a stream then waits for stock.
    pub(crate) fn ran_dry(&mut self) {
        if let Some(c) = &mut self.stream {
            c.starved |= c.stream.ran_dry(c.start, &c.dry);
        }
    }

    /// Whether the source has got far enough for the next packet.
    fn gate(&mut self) -> Gate {
        if let Some((growing, read)) = &self.growing {
            return growing.before_packet(read.load(Ordering::Acquire));
        }
        let Some(connection) = &mut self.stream else {
            return Gate::Go;
        };
        connection
            .stream
            .before_packet(connection.start, &mut connection.starved)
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
        if packet.track_id != self.track_id {
            return Ok(Step::More);
        }

        let start = self.seconds(packet.pts.get());
        let decoded = match self.decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A stream's packet cut by dropped bytes may fail in any way (AAC: I/O,
            // unsupported): the next one is whole.
            Err(e) => return self.skip(e),
        };
        if let Some(connection) = &mut self.stream {
            connection.refused = false;
            connection.meter.packet();
        }

        let skip = ((self.skip_until - start).max(0.0) * f64::from(self.rate_in)) as usize;
        stereo_planes(&decoded, &mut self.interleaved, skip, &mut self.pending);
        self.give(out)?;
        Ok(Step::More)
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
    fn skip(&mut self, error: Failure) -> Result<Step, String> {
        match (&mut self.stream, error) {
            (Some(connection), _) => connection.refused = true,
            (None, Failure::DecodeError(_)) => {}
            (None, error) => return Err(error.to_string()),
        }
        Ok(Step::More)
    }

    /// A newer deck reads the stream: this one is over.
    fn superseded(&self) -> bool {
        let stream = self.stream.as_ref();
        stream.is_some_and(|c| !c.stream.owns(c.claim))
    }

    /// No more packets: the end, or a stream's next connection, or its thread is lost.
    fn through(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        let end = self.flush(out)?;
        let Some(c) = self.stream.as_ref().filter(|_| !self.superseded()) else {
            return Ok(end);
        };
        if c.meter.lost() {
            // Ogg has its header at a title's start only: no use to look for one here.
            // Nor where the packets are there and do not decode.
            if c.refused || self.format.format_info().format == FORMAT_ID_OGG {
                return Err(STREAM_LOST.into());
            }
        }
        match c.stream.after(c.start) {
            After::More => Ok(Step::Again),
            After::Nothing => Ok(end),
        }
    }

    /// The format goes on with a new track, perhaps of another codec or rate.
    fn chain(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
        self.flush(out)?;
        let track = self
            .format
            .first_track(TrackType::Audio)
            .ok_or("no audio track")?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).cloned();
        let params = params.ok_or("no audio parameters")?;
        self.track_id = track.id;
        self.time_base = track.time_base;
        self.decoder = audio_decoder(&params)?;

        let rate_out = self.rate_out;
        self.rate_in = params.sample_rate.unwrap_or(rate_out);
        self.pending.iter_mut().for_each(Vec::clear);
        self.converter = converter(self.rate_in, rate_out)?;
        Ok(Step::More)
    }

    /// The file is over: what the resampler still holds comes out.
    fn flush(&mut self, out: &mut Vec<f32>) -> Result<Step, String> {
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

/// A decoded buffer as two planes, dropping its first `skip` frames.
/// Mono goes to both sides; a third channel and beyond (centre, surrounds) are folded in.
fn stereo_planes(
    buf: &GenericAudioBufferRef,
    scratch: &mut Vec<f32>,
    skip: usize,
    planes: &mut [Vec<f32>; 2],
) {
    let channels = buf.num_planes().max(1);
    scratch.clear();
    buf.copy_to_vec_interleaved(scratch);

    for frame in scratch.chunks_exact(channels).skip(skip) {
        let (left, right) = match channels {
            1 => (frame[0], frame[0]),
            2 => (frame[0], frame[1]),
            _ => fold(frame),
        };
        planes[0].push(left);
        planes[1].push(right);
    }
}

/// More than two channels to stereo: odd extras go left, even ones right, the centre to both.
fn fold(frame: &[f32]) -> (f32, f32) {
    const CENTRE: usize = 2;
    const LFE: usize = 3;
    let mut left = frame[0];
    let mut right = frame[1];

    for (index, sample) in frame.iter().enumerate().skip(CENTRE) {
        if index == LFE {
            continue;
        }
        if index == CENTRE {
            left += sample * SIDE_SHARE;
            right += sample * SIDE_SHARE;
            continue;
        }
        if index % 2 == 0 {
            left += sample * SIDE_SHARE;
        } else {
            right += sample * SIDE_SHARE;
        }
    }
    let norm = 1.0 / (1.0 + SIDE_SHARE * (frame.len() as f32 - 2.0) / 2.0);
    (left * norm, right * norm)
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
mod tests {
    use super::*;
    use crate::testwav::{dir, tone_at};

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
        let dir = dir("convert");
        let path = tone_at(&dir, "a", 1, HZ);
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
        let _ = std::fs::remove_dir_all(dir);
    }
}
