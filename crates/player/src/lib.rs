//! The player behind every mode. A mode decides what comes next (a [`Chooser`]) and how
//! things look; the player does the rest the same way for all of them.
//!
//! ```text
//!   mode ──commands──▶ Player ──▶ worker thread ──▶ Engine (decks, mix, DSP, output)
//!     ▲                              │  ├─ jobs: download, next song, transition plan
//!     │                              │  ├─ Library (Navidrome, AudioMuse-AI)
//!     └──events, status, levels──────┘  └─ Haptik (buttplug.io)
//! ```

mod cache;
pub mod catalog;
mod chooser;
pub mod connect;
mod core;
mod date;
#[cfg(feature = "demo")]
mod demo;
mod fetches;
pub mod history;
mod library;
mod mixer;
pub mod offline;
mod pool;
mod runner;
mod secrets;
mod settings;
mod source;

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use klang_dsp::{DspSettings, Layout, Levels};

pub use catalog::Sound;
pub use chooser::{Chooser, Context, List, Path, Radio, Shuffle};
pub use date::{days_from_civil, today};
pub use klang_dsp::{Place, Position, Strip};
pub use klang_engine::{Ending, OutputDevice, devices};
pub use klang_haptik::{Device, Status as HaptikStatus};
pub use klang_navidrome::{Album, AlbumOrder, Song};
pub use library::{Error as LibraryError, Library};
pub use mixer::Made;
pub use secrets::KeyStore;
pub use settings::{AskServer, Loudness, Mix, MixMode, Settings, cache_dir, path as settings_path};

// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A song started; it is the current one now.
    Playing(Song),
    /// The song after the current one is ready, and how it will follow.
    Next(Song, Made),
    Mixing {
        from: Song,
        to: Song,
    },
    /// A song could not be fetched or played and was skipped.
    Failed {
        song: Song,
        why: String,
    },
    /// Nothing plays and the chooser has nothing more.
    Idle,
    /// Something that is not about one song went wrong (a server, the device).
    Trouble(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    pub song: Option<Song>,
    pub next: Option<(Song, Made)>,
    pub position_s: f64,
    pub length_s: Option<f64>,
    pub paused: bool,
    /// 0 to 1 while a mix runs.
    pub mixing: Option<f32>,
    pub layout: Layout,
    /// Points can be heard binaurally on this device; without it (above 48 kHz)
    /// headphones are heard on speakers.
    pub binaural: bool,
    pub haptik: Option<HaptikStatus>,
    /// While several songs play at once: each song id with its level and how loud it
    /// sounds now.
    pub voices: Vec<(String, f32, f32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Library(LibraryError),
    Engine(klang_engine::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Library(why) => write!(f, "{why}"),
            Error::Engine(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Command {
    Start(Song, Option<Box<dyn Chooser>>, Start),
    Scene(Vec<Part>, f32),
    Choose(Box<dyn Chooser>),
    Skip,
    Pause,
    Resume,
    Seek(f64),
    Stop,
    Volume(f32),
    Dsp(Box<DspSettings>),
    Mix(Box<Mix>),
    Quit,
}

/// How a song started by [`Player::start`] comes in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    /// At once; what played stops.
    Cut,
    /// Crossfades over this many seconds from what plays.
    Fade(f64),
}

/// One song of several heard at once, see [`Player::voices`].
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub song: Song,
    pub gain: f32,
    /// Where a new voice starts in its song.
    pub start_s: f64,
}

/// One song in a mode's own scene, see [`Player::scene`]: a voice that may also play
/// once, sound from a place and through its own strip.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub song: Song,
    pub gain: f32,
    /// Where a new part starts in its song.
    pub start_s: f64,
    pub ending: Ending,
    pub place: Place,
    pub strip: Strip,
}

impl From<Voice> for Part {
    /// A voice loops, flat, as recorded.
    fn from(voice: Voice) -> Part {
        Part {
            song: voice.song,
            gain: voice.gain,
            start_s: voice.start_s,
            ending: Ending::Loop,
            place: Place::Flat,
            strip: Strip::default(),
        }
    }
}

/// The haptics, replaceable while playing (a new Intiface address).
pub(crate) type HaptikSlot = Arc<Mutex<Option<Arc<klang_haptik::Haptik>>>>;

/// Levels kept for a mode that falls behind, about 1.5 s.
const LEVELS_KEPT: usize = 64;

pub struct Player {
    commands: Sender<Command>,
    events: Receiver<Event>,
    levels: Receiver<Levels>,
    status: Arc<Mutex<Status>>,
    settings: Arc<Mutex<Settings>>,
    library: Library,
    haptik: HaptikSlot,
    worker: Option<JoinHandle<()>>,
}

impl Player {
    /// Opens the servers, the output and the haptics the settings name.
    pub fn open(settings: Settings) -> Result<Player, Error> {
        let cache = cache_dir();
        let library = Library::open(&settings, &cache).map_err(Error::Library)?;
        Player::with_library(settings, library, cache)
    }

    /// A player over the demo library from the synced world, with its own cache.
    #[cfg(feature = "demo")]
    pub fn demo(settings: &Settings) -> Result<Player, Error> {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
        let cache = cache_dir().with_file_name("klang-demo");
        let library = Library::demo(&world, &cache).map_err(Error::Library)?;
        // Test runs play into a silent device: KLANG_DEVICE=alsa:null.
        let mut settings = settings.clone();
        settings.output.device = std::env::var("KLANG_DEVICE")
            .ok()
            .or(settings.output.device);
        Player::with_library(settings, library, cache)
    }

    /// A player over `library` (e.g. the demo's), keeping analyses in `cache`.
    pub fn with_library(
        settings: Settings,
        library: Library,
        cache: std::path::PathBuf,
    ) -> Result<Player, Error> {
        let engine = klang_engine::Engine::start(settings.engine()).map_err(Error::Engine)?;

        // A bad Intiface address leaves the haptics off; `connect_haptik` says why.
        let haptik = match settings.haptik.url.is_empty() {
            true => None,
            false => {
                klang_haptik::Haptik::start(&settings.haptik.url, settings.haptik.prefs.clone())
                    .map_err(|e| log::warn!("haptics: {e}"))
                    .ok()
                    .map(Arc::new)
            }
        };
        let haptik: HaptikSlot = Arc::new(Mutex::new(haptik));

        let (commands, command_rx) = crossbeam_channel::unbounded();
        let (event_tx, events) = crossbeam_channel::unbounded();
        let (level_tx, levels) = crossbeam_channel::bounded(LEVELS_KEPT);
        // Known before the first tick, so no mode reads a wrong "not binaural".
        let status = Arc::new(Mutex::new(Status {
            binaural: engine.status().binaural,
            ..Status::default()
        }));
        let settings = Arc::new(Mutex::new(settings));

        let wires = runner::Wires {
            commands: command_rx,
            events: event_tx,
            levels: level_tx,
            status: status.clone(),
        };
        let parts = runner::Parts {
            engine,
            library: library.clone(),
            haptik: haptik.clone(),
            settings: settings.clone(),
            cache,
        };
        let worker = runner::spawn(parts, wires);

        Ok(Player {
            commands,
            events,
            levels,
            status,
            settings,
            library,
            haptik,
            worker: Some(worker),
        })
    }

    /// Search, albums, similar songs and more, for a mode to build on.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Plays `song` now, cut. What follows still comes from the chooser.
    pub fn play(&self, song: Song) {
        self.send(Command::Start(song, None, Start::Cut));
    }

    /// Plays `song` now, the way `how` says, and lets `chooser` (if any) pick what follows.
    pub fn start(&self, song: Song, chooser: Option<Box<dyn Chooser>>, how: Start) {
        self.send(Command::Start(song, chooser, how));
    }

    /// Plays several songs at once, each at its level (0..1), levels gliding over
    /// `fade_s`: songs the wind carries past. A song already heard keeps its place, a new
    /// one fades in from `start_s`, one left out fades away. Songs play as their files
    /// arrive. `start` ends the voices. At most six.
    pub fn voices(&self, voices: Vec<Voice>, fade_s: f32) {
        let parts = voices.into_iter().map(Part::from).collect();
        self.send(Command::Scene(parts, fade_s));
    }

    /// Plays `parts` at once, a mode's own scene: like [`Player::voices`], but each part
    /// may play once (it leaves the scene at its end), sound from a place around the
    /// listener and through its own strip. Parts sounding already keep playing and move,
    /// new ones glide in over `fade_s` once their files are local, the rest glide out.
    pub fn scene(&self, parts: Vec<Part>, fade_s: f32) {
        self.send(Command::Scene(parts, fade_s));
    }

    /// Hands over what decides the songs to come. The queued next song is chosen anew.
    pub fn choose(&self, chooser: impl Chooser + 'static) {
        self.send(Command::Choose(Box::new(chooser)));
    }

    /// Goes to the next song at once.
    pub fn skip(&self) {
        self.send(Command::Skip);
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

    /// New sound settings, heard at once. A changed layout takes effect on the next open.
    pub fn set_dsp(&self, dsp: DspSettings) {
        self.send(Command::Dsp(Box::new(dsp)));
    }

    /// New mix settings, used from the next transition on.
    pub fn set_mix(&self, mix: Mix) {
        self.send(Command::Mix(Box::new(mix)));
    }

    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// What the music sounds like, each value released when it is heard.
    pub fn levels(&self) -> &Receiver<Levels> {
        &self.levels
    }

    pub fn status(&self) -> Status {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    fn haptik(&self) -> Option<Arc<klang_haptik::Haptik>> {
        self.haptik.lock().ok().and_then(|haptik| haptik.clone())
    }

    /// The devices Intiface lists; none while the haptics are off.
    pub fn devices(&self) -> Vec<Device> {
        self.haptik()
            .map(|haptik| haptik.devices())
            .unwrap_or_default()
    }

    /// Connects to Intiface Central at `url` (empty: haptics off), keeping the device
    /// settings. A bad address is refused with the reason.
    pub fn connect_haptik(&self, url: &str) -> Result<(), String> {
        let url = url.trim();
        let prefs = match self.haptik() {
            Some(haptik) => haptik.prefs(),
            None => self.settings().haptik.prefs,
        };
        let started = match url.is_empty() {
            true => None,
            false => Some(Arc::new(
                klang_haptik::Haptik::start(url, prefs).map_err(|e| e.to_string())?,
            )),
        };
        if let Ok(mut slot) = self.haptik.lock() {
            // The old connection stops its devices as it drops.
            *slot = started;
        }
        if let Ok(mut settings) = self.settings.lock() {
            settings.haptik.url = url.to_string();
        }
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.settings
            .lock()
            .map(|settings| settings.clone())
            .unwrap_or_default()
    }

    fn send(&self, command: Command) {
        // The worker only ends on Quit, so a send can only fail during Drop.
        let _ = self.commands.send(command);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.send(Command::Quit);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
