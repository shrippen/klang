//! The audio engine: plays one scene of local files (single tracks, beat-matched mixes,
//! many voices at once), runs the DSP chain and plays the result through cpal. Knows
//! nothing of servers or modes.
//!
//! ```text
//!   Engine (handle) ──set(scene), commands──▶ render thread ──▶ output ring ──▶ cpal callback
//!                                   │  Stage: sources ◀─ decoders (file → stereo @ device rate)
//!                                   │    levels gliding, plan curves, tempo, deck EQ
//!                                   │  Analyzer ─▶ levels, released when they are heard
//!                                   └  Chain (EQ, upmix, limiter, …)
//!   Engine ◀──events, levels, status──┘
//! ```
//! Only the render thread touches decks and DSP; the cpal callback only copies samples,
//! converted to the device's format where the engine has the card alone.
//! [`Engine::offline`] runs the same mixer without device, clock or threads, for tests.

#[cfg(test)]
mod behaviour;
#[cfg(test)]
mod counting;
mod deck;
mod decode;
mod decoders;
mod envelope;
mod excerpt;
mod fdk;
mod growing;
mod mix;
mod offline;
mod output;
mod pace;
mod rates;
mod render;
mod resample;
mod reserve;
mod scene;
mod spatial;
mod stage;
mod stream;
mod tempo;
#[cfg(test)]
mod testwav;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use klang_dsp::{DspSettings, Head, Layout, Levels};

pub use decode::{FileFormat, Samples};
pub use envelope::{Bands, Waveforms, waveforms};
pub use excerpt::{Excerpt, excerpt, whole_mono};
pub use fdk::take_missed_sbr;
pub use growing::{Growing, State as GrowingState};
pub use output::{
    DEFAULT_OUTPUT, Format, Held, Opened, OutputDevice, Sink, SinkNews, SinkWatch, devices,
};
pub use scene::{Begin, Ending, Hurry, Ramp, Scene, Side, Source};
pub use stream::{FILL_AHEAD, STREAM_LOST, Stream};
pub use tempo::{FASTEST, NORMAL, SLOWEST};

/// One file to play.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// The caller's id, handed back in events.
    pub id: String,
    pub path: PathBuf,
    /// Loudness correction, e.g. ReplayGain. Another one while it plays is the same song:
    /// its level glides there.
    pub gain_db: f32,
    /// Seconds, when the caller knows better than the file.
    pub length_s: Option<f64>,
    /// The file is still being written (a download): it starts once its first bytes are
    /// there, waits silently when decoding catches up, and seeks only once complete.
    /// `None`: the file is complete.
    pub growing: Option<Growing>,
    /// A source without end, e.g. a radio station: `path`, `length_s` and `growing` are
    /// ignored, it has no length, does not seek and plays once. See [`Stream`].
    pub stream: Option<Stream>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A track became the playing one.
    Started { id: String },
    /// A mix from one track into the next began, `from_s` seconds into the one going
    /// out: later than its plan says where that moment was past already.
    Mixing {
        from: String,
        to: String,
        from_s: f64,
    },
    /// A track played to its end, was mixed out, or a seek in the next one cut its mix off.
    Ended { id: String },
    /// A track could not be played. A voice drops out; a single track stops what was
    /// queued after it too, and `Idle` follows.
    Failed { id: String, why: String },
    /// Nothing is playing and nothing is queued.
    Idle,
    /// The output device went away and nothing is heard: [`Engine::set_output`] plays on.
    DeviceLost { why: String, cause: Loss },
    /// The output asked for could not be opened; the one before plays on. At the start,
    /// a card that cannot be had alone is shared instead, and the default device stands in
    /// for one that does not open at all.
    OutputFailed {
        why: String,
        /// Why the card could not be had alone; none: something else failed.
        denied: Option<Denied>,
    },
}

impl Event {
    fn output_failed(error: &Error) -> Event {
        let denied = match error {
            Error::NotExclusive(why) => Some(*why),
            _ => None,
        };
        Event::OutputFailed {
            why: error.to_string(),
            denied,
        }
    }
}

/// What took the output away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// It vanished, or would not open again.
    Gone,
    /// Another program asked for the card and got it.
    TakenBack,
}

/// Where playback stands, refreshed by the render thread.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    pub playing: Option<String>,
    /// The second of `playing` that is heard now: never before where it began or was
    /// sought to, and never going back without a jump.
    pub position_s: f64,
    /// The second the engine has rendered to, ahead of `position_s` by the way out: what
    /// is planned into the song must lie past it.
    pub rendered_s: f64,
    pub length_s: Option<f64>,
    pub paused: bool,
    pub queued: Option<String>,
    /// 0 to 1 while a mix runs.
    pub mixing: Option<f32>,
    /// A [`Stream`] has nothing to play yet: it connects or refills.
    pub waiting: bool,
    /// While several voices play: each track id with its level (the gain it glides to) and
    /// how loud it sounds now (after strip and place, a peak with a short release).
    pub voices: Vec<(String, f32, f32)>,
    pub rate: u32,
    pub layout: Layout,
    /// Points can be heard binaurally at this rate. Without it (above 48 kHz Steam Audio
    /// has no HRTF) headphones are heard on speakers.
    pub binaural: bool,
    /// The device played into; none without one (offline, or none would open).
    pub output: Option<Opened>,
    /// What becomes of the playing file on the way into the mix.
    pub signal: Option<Signal>,
    /// How many outputs have opened: tells a new one from the one before, also where both
    /// read the same; the card taking another song's rate is none. 0 offline.
    pub openings: u64,
}

/// What the engine does to the file of the source heard, before the sound chain.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Signal {
    pub file: FileFormat,
    /// Hz it is decoded to; another rate than the file's: resampled.
    pub rate: u32,
    /// Read between two decoded frames: interpolated.
    pub between: bool,
    /// Linear, curves included; 1 as the file is.
    pub level: f32,
    /// The loudness correction (ReplayGain) applied, linear.
    pub correction: f32,
    /// Something is mixed into it, or over it: another source, a curve, a strip, a place.
    pub joined: bool,
    /// The flat mix is heard from two speakers in the room, for a head that is followed.
    pub room: bool,
    /// Stretched to another tempo.
    pub stretched: bool,
    /// Its pitch moved, apart from its tempo.
    pub pitched: bool,
    /// The limiter altered what came out, since this song or the last jump.
    pub limited: bool,
}

/// Who else plays through the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sharing {
    /// Through the sound server, beside other programs.
    #[default]
    Shared,
    /// The card alone and unconverted (ALSA's `front:` device): no other program is heard.
    Exclusive,
}

/// The rate of a card open alone; a shared output keeps the sound server's either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rates {
    /// One rate for every song, others are converted.
    #[default]
    Fixed,
    /// The card takes the next song's rate where nothing else sounds, never mid-song.
    Follow,
}

/// Why a card cannot be had alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    /// The chosen output is no card: the default, a sound server, HDMI, one that is gone.
    NoCard,
    /// Another program plays on it directly.
    Busy,
    /// Another program keeps it reserved.
    Reserved,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Config {
    /// A cpal device id from [`devices`]; none means the system default.
    pub device: Option<String>,
    /// Whether the device is opened through the sound server or alone.
    pub sharing: Sharing,
    pub rates: Rates,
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
    NotExclusive(Denied),
    Decode(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoDevice => write!(f, "no audio output device found"),
            Error::Device(why) => write!(f, "the audio device failed: {why}"),
            Error::NotExclusive(why) => write!(f, "no exclusive playback: {why}"),
            Error::Decode(why) => write!(f, "the file cannot be decoded: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = match self {
            Denied::NoCard => "the chosen output is not a sound card of its own",
            Denied::Busy => "another program is using the device",
            Denied::Reserved => "another program keeps the device reserved",
        };
        f.write_str(why)
    }
}

// One value per transition or command; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
enum Command {
    Set(Scene),
    Pause,
    Resume,
    Seek(f64),
    Stop,
    Volume(f32),
    Tempo(f64),
    Dsp(Box<DspSettings>),
    Output(output::Wanted),
    Head(Option<Head>),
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
    /// Opens the output and starts the render thread. Without a device that opens it runs
    /// silent, tells [`Event::DeviceLost`], and [`Engine::set_output`] tries again.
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
        let mut mixer = mix::Mixer::new(opener, config.layout, &config, event_tx);
        // The status is whole from the start, as on the render thread.
        if let Ok(mut status) = status.lock() {
            mixer.publish(&mut status, 0);
        }
        let offline = offline::Offline {
            mixer,
            commands: command_rx,
            levels: level_tx,
            status: status.clone(),
            #[cfg(test)]
            latency: 0,
            #[cfg(test)]
            card: None,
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

    /// As if what is rendered were heard `frames` frames later, which an offline engine has
    /// no device for.
    #[cfg(test)]
    fn set_latency(&self, frames: usize) {
        let Drive::Offline(offline) = &self.drive else {
            return;
        };
        offline.lock().unwrap().latency = frames;
    }

    /// As if the output moved to one at `rate`, which an offline engine has no device for.
    #[cfg(test)]
    fn move_to(&self, rate: u32) {
        let Drive::Offline(offline) = &self.drive else {
            return;
        };
        let mut offline = offline.lock().unwrap();
        let layout = self.status().layout;
        offline.mixer.move_to(rate, layout);
    }

    /// Stands in for a card open alone that offers `rates`; `opens` whether it opens at one.
    #[cfg(test)]
    fn card(&self, rates: &[u32], opens: fn(u32) -> bool) {
        let Drive::Offline(offline) = &self.drive else {
            return;
        };
        let mut offline = offline.lock().unwrap();
        offline.mixer.follow(rates::Offered::exact(rates));
        offline.card = Some(offline::Card {
            opens,
            switched: Vec::new(),
        });
    }

    /// Each change of the card's rate: after how many frames of that render, and to what.
    #[cfg(test)]
    fn switched(&self) -> Vec<(usize, u32)> {
        let Drive::Offline(offline) = &self.drive else {
            return Vec::new();
        };
        let mut offline = offline.lock().unwrap();
        let card = offline.card.as_mut().expect("a card");
        std::mem::take(&mut card.switched)
    }

    /// What sounds from now on: sources already sounding keep playing, new ones begin as
    /// they say, the rest glide out. See [`Scene`].
    pub fn set(&self, scene: Scene) {
        self.send(Command::Set(scene));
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

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        self.send(Command::Volume(volume));
    }

    /// Plays faster or slower at the same pitch, [`SLOWEST`] to [`FASTEST`]; [`NORMAL`] is
    /// the music bit for bit. All that sounds goes faster: sources keep their time, so
    /// begins, plans and fades count in the track's seconds.
    pub fn set_tempo(&self, tempo: f64) {
        self.send(Command::Tempo(tempo));
    }

    /// Plays on through another output (none: the system's default) in `layout`, from where
    /// every source stands. An offline engine only takes the layout.
    ///
    /// [`Sharing::Exclusive`] needs a card of its own; where it cannot be had,
    /// [`Event::OutputFailed`] says why and the output before plays on.
    pub fn set_output(
        &self,
        device: Option<String>,
        sharing: Sharing,
        rates: Rates,
        layout: Layout,
    ) {
        self.send(Command::Output(output::Wanted {
            device,
            sharing,
            rates,
            rate: None,
            layout,
        }));
    }

    /// Takes new sound settings while playing. The layout is the output's: see
    /// [`Engine::set_output`].
    pub fn set_dsp(&self, settings: &DspSettings) {
        self.send(Command::Dsp(Box::new(settings.clone())));
    }

    /// Where to tell how the listener's head is turned, from any thread.
    pub fn listener(&self) -> Listener {
        Listener(self.commands.clone())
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

/// The one who listens: how their head is turned. While it is told, on headphones
/// ([`klang_dsp::Hearing`]), the music comes from two speakers that stand still in the room
/// and points keep their place, and less is rendered ahead, so a turn is heard soon.
#[derive(Clone)]
pub struct Listener(Sender<Command>);

impl Listener {
    /// The head from now on; none: it is not followed, the music is flat as ever.
    pub fn turn(&self, head: Option<Head>) {
        // Without an engine there is no one to hear it.
        let _ = self.0.send(Command::Head(head));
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
