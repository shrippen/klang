//! The audio engine: plays one scene of local files (single tracks, beat-matched mixes,
//! many voices at once), runs the DSP chain and plays the result through cpal. Knows
//! nothing of servers or modes.
//!
//! ```text
//!   Engine (handle) ──set(scene), commands──▶ render thread ──▶ output ring ──▶ cpal callback
//!                                   │  Stage: sources ◀─ decoders (file → stereo @ device rate)
//!                                   │    levels gliding, plan curves, varispeed, deck EQ
//!                                   │  Analyzer ─▶ levels, released when they are heard
//!                                   └  Chain (EQ, upmix, limiter, …)
//!   Engine ◀──events, levels, status──┘
//! ```
//! Only the render thread touches decks and DSP; the cpal callback only copies samples.
//! [`Engine::offline`] runs the same mixer without device, clock or threads, for tests.
//! `play`, `queue` and `voices` are scenes too, written for the caller.

#[cfg(test)]
mod behaviour;
mod deck;
mod decode;
mod decoders;
mod excerpt;
mod mix;
mod offline;
mod output;
mod pace;
mod render;
mod scene;
mod spatial;
mod stage;
#[cfg(test)]
mod testwav;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use klang_dsp::{DspSettings, Layout, Levels, Plan};

pub use excerpt::{Excerpt, excerpt};
pub use output::{OutputDevice, devices};
pub use scene::{Begin, Ending, Ramp, Scene, Side, Source};

/// One file to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// The caller's id, handed back in events.
    pub id: String,
    pub path: PathBuf,
    /// Loudness correction, e.g. ReplayGain.
    pub gain_db: f32,
    /// Seconds, when the caller knows better than the file.
    pub length_s: Option<f64>,
}

/// One voice of several playing at once: a track at a level (0..1), starting at `start_s`
/// when it is new. See [`Engine::voices`].
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub track: Track,
    pub gain: f32,
    pub start_s: f64,
}

/// How the queued track follows the playing one.
// One value per transition or command; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Transition {
    /// Starts the moment the playing one ends.
    Gapless,
    /// Equal-power crossfade of this many seconds.
    Crossfade(f64),
    /// Crossfade of this many seconds, starting at once.
    Now(f64),
    /// A full plan, e.g. a beat-matched smart mix.
    Plan(Plan),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A track became the playing one.
    Started { id: String },
    /// A mix from one track into the next began.
    Mixing { from: String, to: String },
    /// A track played to its end (or was mixed out).
    Ended { id: String },
    /// A track could not be played. A voice drops out; a single track stops what was
    /// queued after it too, and `Idle` follows.
    Failed { id: String, why: String },
    /// Nothing is playing and nothing is queued.
    Idle,
    /// The output device went away; start a new engine.
    DeviceLost { why: String },
}

/// Where playback stands, refreshed by the render thread.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    pub playing: Option<String>,
    pub position_s: f64,
    pub length_s: Option<f64>,
    pub paused: bool,
    pub queued: Option<String>,
    /// 0 to 1 while a mix runs.
    pub mixing: Option<f32>,
    /// While several voices play: each track id with the level heard now.
    pub voices: Vec<(String, f32)>,
    pub rate: u32,
    pub layout: Layout,
    /// Points can be heard binaurally at this rate. Without it (above 48 kHz Steam Audio
    /// has no HRTF) headphones are heard on speakers.
    pub binaural: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    /// A cpal device id from [`devices`]; none means the system default.
    pub device: Option<String>,
    /// The layout wanted; the device may offer fewer channels, then it falls back.
    pub layout: Layout,
    pub dsp: DspSettings,
    /// Master volume, linear.
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    NoDevice,
    Device(String),
    Decode(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoDevice => write!(f, "no audio output device found"),
            Error::Device(why) => write!(f, "the audio device failed: {why}"),
            Error::Decode(why) => write!(f, "the file cannot be decoded: {why}"),
        }
    }
}

impl std::error::Error for Error {}

// One value per transition or command; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Command {
    Set(Scene),
    Play(Track),
    Queue(Track, Transition),
    Unqueue,
    Pause,
    Resume,
    Seek(f64),
    Stop,
    Volume(f32),
    Dsp(Box<DspSettings>),
    Voices(Vec<Voice>, f32),
    Quit,
}

/// Levels kept for a reader that falls behind, about 1.5 s.
const LEVELS_KEPT: usize = 64;

pub struct Engine {
    commands: Sender<Command>,
    events: Receiver<Event>,
    levels: Receiver<Levels>,
    status: Arc<Mutex<Status>>,
    drive: Drive,
}

/// What turns commands into sound.
enum Drive {
    /// The render thread, into the output device in real time.
    Thread(Option<JoinHandle<()>>),
    /// Nothing until [`Engine::render`] asks.
    Offline(Box<Mutex<offline::Offline>>),
}

impl Engine {
    /// Opens the output and starts the render thread.
    pub fn start(config: Config) -> Result<Engine, Error> {
        let (commands, command_rx) = crossbeam_channel::unbounded();
        let (event_tx, events) = crossbeam_channel::unbounded();
        let (level_tx, levels) = crossbeam_channel::bounded(LEVELS_KEPT);
        let status = Arc::new(Mutex::new(Status::default()));

        let wires = render::Wires {
            commands: command_rx,
            events: event_tx,
            levels: level_tx,
            status: status.clone(),
        };
        let render = render::spawn(config, wires)?;

        Ok(Engine {
            commands,
            events,
            levels,
            status,
            drive: Drive::Thread(Some(render)),
        })
    }

    /// An engine without a device at `rate`: it renders only when [`Engine::render`] asks,
    /// decoding as it goes, the same on every run. For tests and rendering to a file;
    /// `config.device` is not used.
    pub fn offline(config: Config, rate: u32) -> Engine {
        let (commands, command_rx) = crossbeam_channel::unbounded();
        let (event_tx, events) = crossbeam_channel::unbounded();
        let (level_tx, levels) = crossbeam_channel::bounded(LEVELS_KEPT);
        let status = Arc::new(Mutex::new(Status::default()));

        let opener = deck::Opener {
            rate,
            decoding: deck::Decoding::Inline,
        };
        let mixer = mix::Mixer::new(opener, config.layout, &config, event_tx);
        // The status is whole from the start, as on the render thread.
        if let Ok(mut status) = status.lock() {
            mixer.publish(&mut status);
        }
        let offline = offline::Offline {
            mixer,
            commands: command_rx,
            levels: level_tx,
            status: status.clone(),
        };
        Engine {
            commands,
            events,
            levels,
            status,
            drive: Drive::Offline(Box::new(Mutex::new(offline))),
        }
    }

    /// Renders at least `frames` frames (whole blocks of 512) of an offline engine,
    /// interleaved in its layout, after the commands sent so far. `None` for an engine
    /// playing to a device: it renders by itself.
    pub fn render(&self, frames: usize) -> Option<Vec<f32>> {
        let Drive::Offline(offline) = &self.drive else {
            return None;
        };
        let mut offline = offline.lock().ok()?;
        Some(offline.render(frames))
    }

    /// What sounds from now on: sources already sounding keep playing, new ones begin as
    /// they say, the rest glide out. See [`Scene`].
    pub fn set(&self, scene: Scene) {
        self.send(Command::Set(scene));
    }

    /// Plays `track` now; whatever played stops.
    pub fn play(&self, track: Track) {
        self.send(Command::Play(track));
    }

    /// Sets what follows the playing track and how. Replaces an earlier queued track.
    pub fn queue(&self, track: Track, transition: Transition) {
        self.send(Command::Queue(track, transition));
    }

    pub fn unqueue(&self) {
        self.send(Command::Unqueue);
    }

    pub fn pause(&self) {
        self.send(Command::Pause);
    }

    pub fn resume(&self) {
        self.send(Command::Resume);
    }

    pub fn seek(&self, seconds: f64) {
        self.send(Command::Seek(seconds));
    }

    /// Plays several tracks at once, each at its level, levels gliding over `fade_s`.
    /// Call again to move them: a track already singing keeps its place, a new one fades
    /// in from silence, one left out fades out and goes. Every voice loops. `play` or
    /// `queue` ends the voices, the loudest carrying on. At most six voices.
    pub fn voices(&self, voices: Vec<Voice>, fade_s: f32) {
        self.send(Command::Voices(voices, fade_s));
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(Command::Volume(volume));
    }

    /// Takes new sound settings while playing. A changed layout needs a new engine.
    pub fn set_dsp(&self, settings: &DspSettings) {
        self.send(Command::Dsp(Box::new(settings.clone())));
    }

    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// Levels of the music, each released when it reaches the ear.
    pub fn levels(&self) -> &Receiver<Levels> {
        &self.levels
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    fn send(&self, command: Command) {
        // The render thread only ends on Quit, so a send can only fail during Drop.
        let _ = self.commands.send(command);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.send(Command::Quit);
        if let Drive::Thread(render) = &mut self.drive
            && let Some(render) = render.take()
        {
            let _ = render.join();
        }
    }
}
