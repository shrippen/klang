//! The player behind every mode. A mode decides what comes next (a [`Chooser`]) and how
//! things look; the player does the rest the same way for all of them.
//!
//! ```text
//!   mode ──commands──▶ Player ──▶ worker thread ──▶ Engine (decks, mix, DSP, output)
//!     ▲                              │  ├─ jobs: download, next song, transition plan
//!     │                              │  ├─ Library (Navidrome, AudioMuse-AI)
//!     └──events, status, levels──────┘  └─ Haptik (buttplug.io)
//! ```

mod ambience;
mod cache;
pub mod catalog;
mod chooser;
pub mod connect;
mod core;
mod date;
#[cfg(feature = "demo")]
mod demo;
mod favourites;
mod fetches;
mod find;
mod grid;
pub mod history;
mod keep;
mod kept;
mod later;
mod library;
pub mod logging;
mod lookback;
mod mixer;
mod namelist;
mod names;
pub mod offline;
mod on_air;
mod path;
mod picks;
mod pool;
mod presets;
mod radio_order;
mod runner;
mod secrets;
mod serverqueue;
mod settings;
mod source;
mod station;
mod tape;
#[cfg(test)]
mod testlog;
mod verdict;
mod waveform;
#[cfg(test)]
mod written;

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use klang_dsp::{Layout, Levels};

pub use catalog::Sound;
pub use chooser::{Chooser, Context, Path, Radio, Seeded, Shuffle, Silence, Tuned};
pub use core::{AirState, OnAir, RadioOrigin, Taped, TitleMark};
pub use core::{
    Begun, Edit, Entry, Guest, Guests, Handover, Meeting, Pause, Queue, Repeat, Rest, Sleep, Spot,
    Tempo, Undo, What,
};
pub use date::{days_from_civil, today};
pub use favourites::KeptStation;
pub use keep::path as queue_path;
pub use klang_audiomuse::FadeStyle;
pub use klang_dsp::{Place, Position, Strip};
pub use klang_engine::{
    Denied, Ending, FileFormat, Format, Held, Opened, OutputDevice, Samples, Sharing, devices,
};
pub use klang_haptik::{Device, Status as HaptikStatus};
pub use klang_navidrome::{
    Album, AlbumOrder, Also, Artist, ArtistInfo, Contributor, DiscTitle, Genre, Hits,
    InternetRadio, Line, Lyrics, Mark, Markable, Movement, Person, Playlist, Release, ReplayGain,
    Rules, Song, Translation, Word,
};
pub use klang_radiobrowser::{
    Directory as RadioDirectory, Found as RadioFound, Kind as RadioKind, Place as RadioPlace,
    Station as RadioStation, Wire as RadioWire,
};
pub use klang_smartmix::SongBeats;
pub use later::Noted;
pub use library::{Error as LibraryError, Library, RadioAge, RulesPage};
pub use lookback::{HeardAlbum, HeardArtist, HeardHour, HeardSong, LookBack};
pub use mixer::Made;
pub use path::{Change, Origin, SoundPath};
pub use picks::Reason;
pub use presets::{
    PRESET_BYTES, PRESET_NAME, Pack, PresetFailure, PresetFetch, PresetState, PresetsCame,
    PresetsHow, preset_folder, preset_home, preset_packs,
};
pub use secrets::KeyStore;
pub use settings::{
    AccentFrom, AskServer, Brightness, DeviceEq, Dj, DjMode, Loudness, Mix, MixMode, OutputRates,
    OutputSharing, Settings, SettingsCell, Theme, Transcode, TransferFormat, cache_dir,
    path as settings_path, write_private,
};
pub use station::{Listed, MIN_SONGS, Mood, Station};
pub use waveform::FineWave;

use crate::core::Input;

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
    /// The settings' equalizer or preamp of an output device changed: to be saved.
    DeviceSound,
    /// The internet radio `radio` (its id), called `name`, names a new title.
    Title {
        radio: String,
        name: String,
        title: String,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    pub song: Option<Song>,
    pub next: Option<(Song, Made)>,
    /// Where the song playing and `next` meet, once `next` waits to begin.
    pub coming: Option<Handover>,
    /// How the song playing came in, if by a transition.
    pub mixed: Option<Handover>,
    /// A mode's own scene is on: what is heard is its voices, or soon will be.
    pub scene: bool,
    /// The mode whose ambience is the scene.
    pub ambience: Option<String>,
    /// Under a mode: leaving it brings no music back, the queue was paused or silent before, or
    /// there is none.
    pub rests: bool,
    /// The station tuned to; none while a mode's scene is on.
    pub station: Option<Station>,
    /// The internet radio tuned to; none while a mode's scene sounds.
    pub on_air: Option<OnAir>,
    /// The internet radio that waits, disconnected, under a mode's ambience or scene.
    pub air_waits: Option<OnAir>,
    /// The songs played and to come. A change makes a new one (`Arc::ptr_eq`).
    pub queue: Arc<Queue>,
    /// The queue is one the DJ brings guests to (repeating holds them off for a while).
    pub takes_guests: bool,
    /// The queues laid aside, newest first; a change makes a new list too.
    pub begun: Arc<Vec<Begun>>,
    /// The queue the last put on replaced, while it can still come back.
    pub undo: Option<Arc<Undo>>,
    pub position_s: f64,
    pub length_s: Option<f64>,
    pub paused: bool,
    /// The sleep timer.
    pub sleep: Rest,
    /// The tempo of the songs; none where it cannot be changed (not offered by the
    /// settings, a mode, the radio): there it is normal.
    pub tempo: Option<Tempo>,
    /// 0 to 1 while a mix runs.
    pub mixing: Option<f32>,
    pub layout: Layout,
    /// Points can be heard binaurally on this device; without it (above 48 kHz)
    /// headphones are heard on speakers.
    pub binaural: bool,
    /// The output played into; `held` says whether it is the chosen one.
    pub output: Option<Opened>,
    /// The way of what is heard, while something is.
    pub path: Option<SoundPath>,
    /// Why the chosen device is not open alone though the settings ask for it.
    pub not_alone: Option<NotAlone>,
    /// The output device the equalizer belongs to; none while there is one for all, or
    /// it is not known.
    pub eq_device: Option<EqDevice>,
    pub haptik: Option<HaptikStatus>,
    /// While several songs play at once: each song id with its level and how loud it
    /// sounds now.
    pub voices: Vec<(String, f32, f32)>,
}

/// An output device as far as its sound goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EqDevice {
    /// Its id, or `sink:…` behind the default device.
    pub id: String,
    /// As a person reads it, where the list of outputs does not have it.
    pub name: Option<String>,
}

/// Why a card asked for alone did not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAlone {
    Denied(Denied),
    /// Another program asked for it and got it.
    Taken,
    /// Anything else the device said.
    Failed,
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
    List {
        songs: Vec<Song>,
        at: usize,
        then: Box<dyn Chooser>,
        how: Start,
        pause: Pause,
    },
    PutOn {
        songs: Vec<Song>,
        at: usize,
        then: Box<dyn Chooser>,
        guests: Guests,
    },
    /// A queue comes back (`TakeUp`, `Undo`), `then` after it.
    Again(Input, Box<dyn Chooser>),
    Scene(Vec<Part>, f32),
    Ambience(String, f32),
    Choose(Vec<Song>, Box<dyn Chooser>),
    /// What only the core has to know.
    Step(Input),
    Back,
    Keep(std::path::PathBuf),
    /// Look at the queue the server keeps.
    Look,
    Transport(Transport),
    Settings(Box<Settings>),
    Haptics(Haptics),
    Quit,
}

/// What becomes of the music that is on.
pub(crate) enum Transport {
    Pause,
    Resume,
    Seek(f64),
    Stop,
    Reopen,
}

/// How a song started by [`Player::start`] comes in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    /// At once; what played stops.
    Cut,
    /// Crossfades over this many seconds from what plays.
    Fade(f64),
}

/// One song in a mode's own scene, see [`Player::scene`]: it loops or plays once, sounds
/// flat or from a place, through its own strip.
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

/// The haptics, replaceable while playing (a new Intiface address).
pub(crate) type HaptikSlot = Arc<Mutex<Option<Arc<klang_haptik::Haptik>>>>;

/// Whether the haptics follow the music.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Haptics {
    Follow,
    /// The devices stand still, whatever plays.
    Rest,
}

/// Levels kept for a mode that falls behind, about 1.5 s.
const LEVELS_KEPT: usize = 64;

/// Whether the library may use AudioMuse-AI.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Muse {
    Ask,
    Skip,
}

pub struct Player {
    commands: Sender<Command>,
    events: Receiver<Event>,
    levels: Receiver<Levels>,
    status: Arc<Mutex<Status>>,
    settings: SettingsCell,
    library: Library,
    haptik: HaptikSlot,
    worker: Option<JoinHandle<()>>,
}

impl Player {
    /// Opens the servers, the output and the haptics the settings name. Servers that are
    /// not set up or not valid do not stop it: the library then fails every load, saying why.
    /// `Muse::Skip` leaves AudioMuse-AI out, e.g. when the server check found it away.
    pub fn open(settings: SettingsCell, muse: Muse) -> Result<Player, Error> {
        Player::open_in(settings, muse, cache_dir(), history::path())
    }

    /// As `open`, with the cache and the play history in the given places: a test's own
    /// folder, never the person's.
    pub fn open_in(
        settings: SettingsCell,
        muse: Muse,
        cache: std::path::PathBuf,
        history: std::path::PathBuf,
    ) -> Result<Player, Error> {
        let mut wanted = settings.get();
        if muse == Muse::Skip {
            wanted.audiomuse.url.clear();
        }

        let library = Library::open(&wanted, &cache, history).map_err(Error::Library)?;
        Player::with_library(settings, library, cache)
    }

    /// A player over the demo library from the synced world, with its own cache.
    #[cfg(feature = "demo")]
    pub fn demo(settings: &SettingsCell) -> Result<Player, Error> {
        Player::demo_in(settings, &cache_dir().with_file_name("klang-demo"))
    }

    /// As `demo`, with the cache (and the lists and log beside it) in `cache`: a test's own
    /// folder, never the person's.
    #[cfg(feature = "demo")]
    pub fn demo_in(settings: &SettingsCell, cache: &std::path::Path) -> Result<Player, Error> {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
        let cache = cache.to_path_buf();
        let library = Library::demo(&world, &cache).map_err(Error::Library)?;
        // Test runs play into a silent device: KLANG_DEVICE=alsa:null.
        settings.edit(|settings| {
            let named = settings.output.device.take();
            settings.output.device = output_device(named);
        });
        Player::with_library(settings.clone(), library, cache)
    }

    /// A player over `library` (e.g. the demo's), keeping analyses in `cache`.
    pub fn with_library(
        settings: SettingsCell,
        library: Library,
        cache: std::path::PathBuf,
    ) -> Result<Player, Error> {
        let held = settings.get();
        let engine = klang_engine::Engine::start(held.engine()).map_err(Error::Engine)?;

        // A bad Intiface address leaves the haptics off; `connect_haptik` says why.
        let haptik = match held.haptik.url.is_empty() {
            true => None,
            false => klang_haptik::Haptik::start(&held.haptik.url, held.haptik.prefs.clone())
                .map_err(|e| log::warn!("haptics: {e}"))
                .ok()
                .map(Arc::new),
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
        library.keep_names();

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

    /// Plays `song` now, cut; it is the whole queue. What follows comes from the chooser.
    pub fn play(&self, song: Song) {
        self.send(Command::Start(song, None, Start::Cut));
    }

    /// Plays `song` now, the way `how` says; it is the whole queue. `chooser` (if any) picks
    /// what follows.
    pub fn start(&self, song: Song, chooser: Option<Box<dyn Chooser>>, how: Start) {
        self.send(Command::Start(song, chooser, how));
    }

    /// `songs` are the new queue, played from the one at `at`; after the last, `then` picks.
    pub fn play_list(
        &self,
        songs: Vec<Song>,
        at: usize,
        then: Box<dyn Chooser>,
        how: Start,
        pause: Pause,
    ) {
        self.send(Command::List {
            songs,
            at,
            then,
            how,
            pause,
        });
    }

    /// The person puts on `songs`, played from the one at `at`, also out of a pause; after
    /// the last, `then` picks. Left before its end for another queue, it is laid aside
    /// (`Status::begun`); a queue from `play_list` or `start` is not.
    pub fn put_on(&self, songs: Vec<Song>, at: usize, then: Box<dyn Chooser>, guests: Guests) {
        self.send(Command::PutOn {
            songs,
            at,
            then,
            guests,
        });
    }

    /// The person tunes to a station: one song of `pool` (not the one playing) is put on as
    /// `put_on` does, and the station's further songs follow; `Status::station` names it until
    /// other music is chosen. An empty pool changes nothing.
    pub fn tune(&self, station: Station, pool: Vec<Song>) {
        let mut tuned = Tuned::new(station, pool);
        let Some(first) = tuned.first(self.status().song.as_ref()) else {
            return;
        };
        self.put_on_endless(first, Box::new(tuned));
    }

    /// Plays the internet radio `radio` until other music is asked for; the queue waits at
    /// its second, and `leave_live` brings it back. `Status::on_air` tells how it stands. A
    /// pause disconnects, and play connects anew.
    pub fn tune_live(&self, radio: InternetRadio) {
        self.send(Command::Step(Input::Live(radio, RadioOrigin::Server)));
    }

    /// As `tune_live`, for a station of the list of the world's radios, at its `place`.
    pub fn tune_listed(&self, station: &RadioStation, place: String) {
        let (radio, origin) = listed(station, place);
        self.send(Command::Step(Input::Live(radio, origin)));
    }

    /// The station of the run before comes back: as `tune_live`, but a mode's ambience or
    /// scene that is on keeps its place, and the station waits under it for `to_queue`.
    pub fn tune_live_back(&self, radio: InternetRadio) {
        self.send(Command::Step(Input::LiveBack(radio, RadioOrigin::Server)));
    }

    /// As `tune_live_back`, for a station of the list.
    pub fn tune_listed_back(&self, station: &RadioStation, place: String) {
        let (radio, origin) = listed(station, place);
        self.send(Command::Step(Input::LiveBack(radio, origin)));
    }

    /// As `put_on` with the one song, after which `then` goes on without end. Repeating is
    /// turned off: "all" would play this queue of one song over and over.
    pub fn put_on_endless(&self, first: Song, then: Box<dyn Chooser>) {
        self.edit(Edit::Repeat(Repeat::Off));
        self.put_on(vec![first], 0, then, Guests::Never);
    }

    /// A queue laid aside plays on from its place, also out of a pause. `then` as in `put_on`.
    pub fn take_up(&self, id: u32, then: Box<dyn Chooser>) {
        self.send(Command::Again(Input::TakeUp(id), then));
    }

    /// The queue the last `put_on` replaced plays again from its place, also out of a pause,
    /// and the one that replaced it is dropped. Only for 30 s, and until the next put on,
    /// take up or scene (`Status::undo`). `then` as in `put_on`.
    pub fn undo(&self, then: Box<dyn Chooser>) {
        self.send(Command::Again(Input::Undo, then));
    }

    /// Drops a queue laid aside.
    pub fn forget(&self, id: u32) {
        self.send(Command::Step(Input::Forget(id)));
    }

    /// Plays `parts` at once, a mode's own scene, each at its level (0..1): it may loop or
    /// play once (it leaves the scene at its end), sound from a place around the listener
    /// and through its own strip. Parts sounding already keep playing and move, new ones
    /// glide in over `fade_s` once their files are local, the rest glide out. `start` ends
    /// the scene.
    pub fn scene(&self, parts: Vec<Part>, fade_s: f32) {
        self.send(Command::Scene(parts, fade_s));
    }

    /// A mode's own sound, until something else is asked for: a scene of one looping part,
    /// the generated loop of `mode`, faded in over `fade_s` once it is rendered. It is no
    /// song: `Status::ambience` names it instead. The queue waits under it, `to_queue` brings
    /// it back as it was (a pause or silence stays). Nothing with the setting `ambience` off;
    /// a mode without a sound ends the scene before.
    pub fn ambience(&self, mode: &str, fade_s: f32) {
        self.send(Command::Ambience(mode.to_string(), fade_s));
    }

    /// Leaves the internet radio: the queue plays on if it played before it, else it waits.
    /// Nothing without a station, or under a mode's scene over it.
    pub fn leave_live(&self) {
        self.send(Command::Step(Input::LeaveLive));
    }

    /// Ends a mode's scene: over `fade_s` its voices give way to the queue's song, where that
    /// waits, or to the station under it. Nothing without a scene.
    pub fn to_queue(&self, fade_s: f32) {
        self.send(Command::Step(Input::ToQueue { fade_s }));
    }

    /// Hands over what decides the songs to come, in place of those the queue still holds.
    pub fn choose(&self, chooser: impl Chooser + 'static) {
        self.follow(Vec::new(), Box::new(chooser));
    }

    /// `songs` follow the one playing, in place of those the queue still holds; after the
    /// last, `then` picks.
    pub fn follow(&self, songs: Vec<Song>, then: Box<dyn Chooser>) {
        self.send(Command::Choose(songs, then));
    }

    /// Changes the queue (`Status::queue`); the song playing goes on.
    pub fn edit(&self, edit: Edit) {
        self.send(Command::Step(Input::Edit(edit)));
    }

    /// Plays the queue's entry with this key, also out of a pause.
    pub fn jump(&self, key: u32) {
        self.send(Command::Step(Input::Jump(key)));
    }

    /// Goes to the next song at once, also out of a pause.
    pub fn skip(&self) {
        self.send(Command::Step(Input::Skip));
    }

    /// Looks whether another device saved a newer queue on the server; it is then listed in
    /// `Status::begun`. At most once a minute, and only for a queue that is kept
    /// (`keep_queue`), which also looks by itself.
    pub fn look_at_server_queue(&self) {
        self.send(Command::Look);
    }

    /// Brings back the queue kept in `file`, silent (`Queue::waits`), and those laid aside
    /// (`begun.yaml` beside it), and keeps them there from now on. `resume` lets it go on. For the app; a short run beside it must not write over
    /// the person's queue (`queue_path`).
    pub fn keep_queue(&self, file: std::path::PathBuf) {
        self.send(Command::Keep(file));
    }

    /// Goes to the song before, or well into a song to its start.
    pub fn back(&self) {
        self.send(Command::Back);
    }

    pub fn pause(&self) {
        self.send(Command::Transport(Transport::Pause));
    }

    /// Ends the pause; a queue that waits goes on.
    pub fn resume(&self) {
        self.send(Command::Transport(Transport::Resume));
    }

    /// Sets the sleep timer: off, a fade-out and pause after a while, or a pause at the end
    /// of the song playing. It turns itself off once it has paused the music.
    pub fn sleep(&self, wish: Sleep) {
        self.send(Command::Step(Input::Sleep(wish)));
    }

    /// Plays the songs faster or slower at the same pitch, until set back. Ignored where
    /// [`Status::tempo`] is none.
    pub fn set_tempo(&self, tempo: Tempo) {
        self.send(Command::Step(Input::Tempo(tempo)));
    }

    /// To this second of the song. On an internet radio held on tape: this long after the oldest
    /// held, the end of which is live.
    pub fn seek(&self, seconds: f64) {
        self.send(Command::Transport(Transport::Seek(seconds)));
    }

    pub fn stop(&self) {
        self.send(Command::Transport(Transport::Stop));
    }

    /// Opens the chosen output anew: it was gone and is there again.
    pub fn reopen_output(&self) {
        self.send(Command::Transport(Transport::Reopen));
    }

    /// New settings, the whole set, kept in the shared cell at once: what changed is
    /// applied at once (output, volume, sound, loudness, mix, haptics prefs; servers and
    /// cache on the next start). Saving the file is the caller's.
    pub fn set(&self, settings: Settings) {
        self.settings.set(settings.clone());
        self.send(Command::Settings(Box::new(settings)));
    }

    /// Applies what the shared cell holds, after [`SettingsCell::change`].
    pub fn take_settings(&self) {
        self.send(Command::Settings(Box::new(self.settings.get())));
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

    /// Whether the haptics follow the music from now on, also those connected later. A new
    /// player's do.
    pub fn haptics(&self, haptics: Haptics) {
        self.send(Command::Haptics(haptics));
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
        self.settings
            .edit(|settings| settings.haptik.url = url.to_string());
        Ok(())
    }

    pub fn settings(&self) -> Settings {
        self.settings.get()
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

/// A station of the list as the player receives it: no cover, no home page.
fn listed(station: &RadioStation, place: String) -> (InternetRadio, RadioOrigin) {
    let radio = InternetRadio {
        id: station.id.clone(),
        name: station.name.clone(),
        stream_url: station.url.clone(),
        ..InternetRadio::default()
    };

    (radio, RadioOrigin::Listed { place })
}

/// The output to play into: in a demo build a headless run stays silent, whatever is chosen
/// while it runs.
fn output_device(named: Option<String>) -> Option<String> {
    #[cfg(feature = "demo")]
    let named = demo_device(named, std::env::var("KLANG_DEVICE").ok());
    named
}

/// The device that plays to nowhere.
#[cfg(feature = "demo")]
const SILENT: &str = "alsa:null";

/// The demo's output: `KLANG_DEVICE` (headless runs), else the one the settings name. If
/// either is the silent one, that.
#[cfg(feature = "demo")]
fn demo_device(named: Option<String>, env: Option<String>) -> Option<String> {
    match named {
        Some(named) if named == SILENT => Some(named),
        named => env.or(named),
    }
}

#[cfg(all(test, feature = "demo"))]
mod demo_device_tests {
    /// The demo's lists and log live in the folder it is opened in, not beside the real cache.
    #[test]
    fn the_demo_keeps_its_files_in_the_folder_given() {
        let dir = tempfile::tempdir().unwrap();
        // Silent whatever the environment says: the named device wins.
        let mut silent = super::Settings::default();
        silent.output.device = Some("alsa:null".to_string());
        let settings = super::SettingsCell::new(silent);
        let player = super::Player::demo_in(&settings, dir.path()).unwrap();
        player.library().note_later("a", 1).unwrap();
        let kept = dir.path().join("later.yaml").exists();
        assert!(kept);
    }

    /// A real card chosen in the settings of a headless run is not opened.
    #[test]
    fn a_headless_run_stays_silent_whatever_is_chosen() {
        let silent = Some("alsa:null".to_string());
        let chosen = super::demo_device(Some("alsa:hw:0".to_string()), silent.clone());
        assert_eq!(chosen, silent);
    }

    /// A test build's silent device stays, whatever the environment says.
    #[test]
    fn the_silent_device_wins_over_the_environment() {
        let named = Some("alsa:null".to_string());
        let chosen = super::demo_device(named, Some("alsa:hw:0".to_string()));
        assert_eq!(chosen.as_deref(), Some("alsa:null"));
        assert_eq!(
            super::demo_device(None, Some("x".into())).as_deref(),
            Some("x")
        );
    }
}
