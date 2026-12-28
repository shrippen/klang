//! The demo's two stations on the air without a network: an endless WAV of the demo's own
//! sound, pushed into the engine's stream as fast as it plays.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use klang_live::{Sink, State, Station};

use super::synth::{self, Spec};
use crate::library::Library;

/// Where the made-up stations are; `.invalid` never resolves.
pub(super) const HOST: &str = "http://radio.invalid/";
const CONTENT_TYPE: &str = "audio/wav";
/// The station whose title is a song of the demo, so that it is found.
const OWN_MUSIC: &str = "harbour-wave";
/// A title no library has.
const UNKNOWN_TITLE: &str = "Marlow Vane - Salt Road";
/// A tune of this length, over and over.
const LOOP_S: u32 = 8;
/// What is sent ahead at once, as a station's burst; then as much as has played.
const AHEAD_S: u32 = 4;
const STEP: Duration = Duration::from_millis(500);
/// Offsets of the two lengths in a WAV header, and where the samples begin.
const RIFF_LENGTH_AT: usize = 4;
const DATA_LENGTH_AT: usize = 40;
const HEADER: usize = 44;
const BYTES_PER_SAMPLE: usize = 2;

pub(crate) fn is_station(url: &str) -> bool {
    url.starts_with(HOST)
}

/// A made-up broadcast; dropping it stops.
pub(crate) struct Broadcast {
    /// Dropped with it, which ends the thread.
    _wake: Sender<()>,
}

impl Broadcast {
    pub(crate) fn start(library: Library, id: &str, mut sink: impl Sink) -> Broadcast {
        let (wake, woken) = mpsc::channel();
        let id = id.to_string();
        let spawned = thread::Builder::new()
            .name("klang-demo-radio".into())
            .spawn(move || {
                let title = title(&library, &id);
                let wav = tune();
                let (header, samples) = wav.split_at(HEADER);
                sink.connected(&Station {
                    name: None,
                    bitrate_kbps: None,
                    content_type: CONTENT_TYPE.into(),
                });
                sink.state(State::Playing);
                sink.title(&title);

                let second = synth::RATE as usize * BYTES_PER_SAMPLE;
                let step = (second as u128 * STEP.as_millis() / 1000) as usize;
                let mut chunks = samples.chunks(step).cycle();
                sink.audio(header);
                for chunk in chunks.by_ref().take(AHEAD_S as usize * second / step) {
                    sink.audio(chunk);
                }
                while woken.recv_timeout(STEP) == Err(RecvTimeoutError::Timeout) {
                    if let Some(chunk) = chunks.next() {
                        sink.audio(chunk);
                    }
                }
            });
        if let Err(why) = spawned {
            log::warn!("demo radio: {why}");
        }
        Broadcast { _wake: wake }
    }
}

fn title(library: &Library, id: &str) -> String {
    // The library's first song.
    let own = library
        .search("", 1)
        .map(|hits| hits.songs)
        .unwrap_or_default();
    match own.first() {
        Some(song) if id == OWN_MUSIC => format!("{} - {}", song.artist, song.title),
        _ => UNKNOWN_TITLE.into(),
    }
}

/// The loop as a WAV whose header promises more than ever comes.
fn tune() -> Vec<u8> {
    let spec = Spec {
        bpm: 96.0,
        key: "D".into(),
        scale: "minor".into(),
        energy: 0.6,
        seconds: LOOP_S,
    };
    let mut wav = synth::wav(&synth::render(&spec));
    for at in [RIFF_LENGTH_AT, DATA_LENGTH_AT] {
        wav[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    }
    wav
}
