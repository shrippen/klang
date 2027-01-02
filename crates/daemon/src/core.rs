//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::{
    Begun, Event, Haptics, Hits, KeyStore, Library, Muse, Part, Player, Queue, SettingsCell, Song,
    Sound,
};
use klang_wire::{Feed, Guests, Json, Levels, Live, Update, Wave};
use serde_json::{Value, json};

use klang_player::connect::{self, Check, Checks, Problem};

use crate::icons;
use crate::mpris::Mpris;
use crate::note::Note;
use crate::panel::Panel;
use crate::views;

mod albums;
mod brought;
mod covers;
mod handover;
mod headphones;
mod herald;
mod history;
mod kept;
mod later;
mod loads;
mod marks;
mod on_air;
mod opening;
mod outputs;
mod places;
mod playlists;
mod presets;
mod queue;
mod radio;
mod remote;
mod repeat;
mod reread;
mod scene;
mod search;
mod settings;
mod sleep;
mod sounds;
mod station;
mod tell;
mod vigil;
mod way;
mod window;

#[cfg(all(test, feature = "demo"))]
use albums::album_by_id;
#[cfg(test)]
use albums::album_order;
use brought::{Brought, Loaded, Then};
use covers::Covers;
#[cfg(all(test, feature = "demo"))]
pub(crate) use herald::Window;
use herald::{Heading, Herald};
#[cfg(test)]
use klang_player::AlbumOrder;
#[cfg(test)]
use klang_player::Settings;
use loads::{Book, Kind, Outcome, Ticket};
use marks::Marks;
#[cfg(any(test, feature = "testing"))]
pub use opening::Scratch;
use opening::Whose;
pub(crate) use queue::After;
use reread::Edits;
use scene::part;
use settings::{Found, NO_KEY_STORE, SettingsFile, read_settings, settings_unread, standing};
pub(crate) use tell::live;
use vigil::Vigil;
use window::Reach;

/// How often the status goes to QML.
const STATUS_EVERY: Duration = Duration::from_millis(100);
/// Said on every page while Navidrome does not answer; the settings name the reason.
const NO_NAVIDROME: &str = "Navidrome does not answer; see the settings";
/// Said on every page when Navidrome answers and does not let the user in.
const REFUSED: &str = "Navidrome refuses the user or password; see the settings";
/// Said on every page, with the reason, when the player could not open.
const NO_PLAYER: &str = "The player did not open";
/// Said on every page while no Navidrome is set up.
const NO_NAVIDROME_SET_UP: &str = "Navidrome is not set up; see the settings";

/// What the background threads hand to `poll`.
enum Arrived {
    Load(Ticket, Loaded),
    /// Settings file and key store, read anew.
    Read(Box<Found>),
    /// Of which `connect`, and what it found.
    Checked(u32, Checks),
    /// Of which `connect`: Navidrome finds ways itself.
    ServerWays(u32),
    Cover(covers::Done),
    Marked(marks::Done),
    /// klang's own answer to a search whose server is away, and why it is.
    Own(Ticket, String, Box<Hits>),
    /// Of which `connect`, the load's number, and the song playing as the server has it now.
    Playing(u32, i32, Box<Song>),
}

/// Where the library comes from.
#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Servers,
    #[cfg(feature = "demo")]
    Demo,
}

pub(crate) struct Core {
    origin: Origin,
    whose: Whose,
    /// The one settings value, shared with the player once it is open.
    settings: SettingsCell,
    settings_file: PathBuf,
    /// Where the queue outlives a restart; none: it does not (the demo, most tests).
    queue_file: Option<PathBuf>,
    /// Where the secrets are kept: the system's key store, in tests memory.
    key_store: KeyStore,
    /// Unless `Read`, the file is kept as it is, for the owner to repair.
    file: SettingsFile,
    /// No key store answered.
    keyless: bool,
    /// Why nothing loads, as the window was told; empty: no such reason.
    standing: String,
    /// Why the last change was not saved; empty: it was.
    unsaved: String,
    /// What was set and is not saved.
    edits: Edits,
    /// File and key store are being read anew; what is set waits.
    reading: bool,
    /// How often they were: the window's fields then show what was read.
    reads: u32,
    player: Option<Player>,
    songs: HashMap<String, Song>,
    /// What the last search asked for, and up to how many of each.
    searched: (String, usize),
    sounds: Vec<Sound>,
    loads: (Sender<Arrived>, Receiver<Arrived>),
    /// Updates made outside `poll`, handed out by the next one.
    pending: Vec<Update>,
    /// Ids of loads, and those asked for before the player opened.
    book: Book,
    covers: Covers,
    marks: Marks,
    /// The song last asked anew for its marks.
    refreshed: Option<String>,
    /// The session bus; none in tests.
    mpris: Option<Mpris>,
    /// The symbol in the panel; none in tests.
    panel: Option<Panel>,
    herald: Herald,
    /// Keeps the screen on for the full screen.
    vigil: Vigil,
    /// Server checks started so far; only the newest counts.
    checks: u32,
    /// What the last checks said of the servers, as told to the window.
    servers: Value,
    reach: Reach,
    last_status: Instant,
    /// Whether a song was heard when the status was last read.
    sounding: bool,
    /// The note of the klangd this one replaced, until the first player opens.
    handover: Option<Note>,
    /// The id of its internet radio, until the server can be asked for it.
    live_again: Option<String>,
    /// At rest without a window; told to each player that opens.
    haptics: Haptics,
    /// Beats heard so far: the window is told the running total.
    beats: i32,
    /// Whether a display of the window reads the samples; off without a window.
    wave: Feed,
    /// Whether a page draws the head, and the yaw it was last told.
    head_feed: Feed,
    head_told: Option<f64>,
    /// The queue QML was last told.
    queue: Arc<Queue>,
    /// The queues laid aside QML was last told.
    begun: Arc<Vec<Begun>>,
    presets: presets::Presets,
    /// The list of the world's radios as last read.
    atlas: places::Atlas,
}

impl Core {
    pub(crate) fn new() -> Core {
        let mut core = Core::at(klang_player::settings_path(), KeyStore::System);
        core.whose = Whose::Person;
        core.mpris = Some(Mpris::open());
        core.panel = Some(Panel::open(icons::write(&core.cache_dir())));
        core.herald = Herald::open();
        core.vigil = Vigil::open();
        if core.origin == Origin::Servers {
            core.queue_file = Some(klang_player::queue_path());
        }
        core
    }

    /// With the settings read from `settings_file`, the secrets kept in `key_store`.
    fn at(settings_file: PathBuf, key_store: KeyStore) -> Core {
        let origin = origin();
        let found = match origin {
            Origin::Servers => read_settings(&settings_file, key_store),
            #[cfg(feature = "demo")]
            Origin::Demo => Found::default(),
        };
        let standing = standing(&found);
        let mut pending = Vec::new();
        if !standing.is_empty() {
            pending.push(Update::Trouble(standing.clone()));
        }
        let loads = channel();
        Core {
            origin,
            whose: Whose::Test,
            settings: SettingsCell::new(found.settings),
            settings_file,
            queue_file: None,
            key_store,
            file: found.file,
            keyless: found.keyless,
            standing,
            unsaved: String::new(),
            edits: Edits::default(),
            reading: false,
            reads: 0,
            player: None,
            songs: HashMap::new(),
            searched: (String::new(), 0),
            sounds: Vec::new(),
            covers: Covers::new(loads.0.clone()),
            marks: Marks::new(loads.0.clone()),
            refreshed: None,
            mpris: None,
            panel: None,
            herald: Herald::default(),
            vigil: Vigil::default(),
            checks: 0,
            servers: Value::Null,
            reach: Reach::No,
            loads,
            pending,
            book: Book::default(),
            last_status: Instant::now(),
            sounding: false,
            handover: None,
            live_again: None,
            haptics: Haptics::Rest,
            beats: 0,
            wave: Feed::Off,
            head_feed: Feed::Off,
            head_told: None,
            queue: Arc::default(),
            begun: Arc::default(),
            presets: presets::Presets::default(),
            atlas: places::Atlas::default(),
        }
    }

    /// Asks each server in the background; the player opens once Navidrome answers.
    /// The demo opens at once.
    pub(crate) fn connect(&mut self) {
        self.leave();
        if self.origin == Origin::Servers {
            self.tell_checking();
            self.ask_servers();
            return;
        }

        let opened = self.open(Muse::Ask);
        if opened.is_ok() {
            self.run_waiting();
            self.tune_in_again();
        }
        let mut told = views::demo_checks(opened.as_ref().err());
        told["serverWays"] = true.into();
        let told = self.connection(told);
        self.pending.push(told);
        self.reach = match opened {
            Ok(()) => Reach::Ready,
            Err(_) => Reach::No,
        };
        self.pending.push(Update::Ready {
            ready: opened.is_ok(),
            muse: self.has_muse(),
        });
    }

    /// Closes the player and what was asked with it.
    fn leave(&mut self) {
        self.player = None;
        self.book.hope();
        // An order on its way asks the old server, and would find no player to play on.
        self.book.drop_order();
        self.book.drop_running(Kind::Way);
        self.covers.reset();
        self.marks.reset();
        self.refreshed = None;
        self.hush_bus();
        self.checks += 1;
    }

    fn tell_checking(&mut self) {
        self.reach = Reach::Checking;
        let told = self.connection(views::checking());
        self.pending.push(told);
        self.pending.push(Update::Ready {
            ready: false,
            muse: false,
        });
    }

    fn ask_servers(&self) {
        let (settings, results) = (self.settings.get(), self.loads.0.clone());
        let check = self.checks;
        std::thread::spawn(move || {
            let checks = connect::check(&settings);
            let reached = checks.navidrome.answers();
            let _ = results.send(Arrived::Checked(check, checks));
            // After the checks: the player's opening does not wait for it.
            if reached && connect::server_ways(&settings) {
                let _ = results.send(Arrived::ServerWays(check));
            }
        });
    }

    /// The checks are in: open the player, without AudioMuse-AI if that did not answer.
    /// Loads run if Navidrome answered, else they fail with the reason.
    fn checked(&mut self, checks: Checks) -> Vec<Update> {
        let muse = match checks.audiomuse {
            Check::Ok => Muse::Ask,
            _ => Muse::Skip,
        };
        let opened = self.open(muse);
        self.servers = views::checks(&checks, opened.as_ref().err());
        let mut updates = vec![self.connection(self.servers.clone())];
        // Ready means the player is open and Navidrome answered, as it always has.
        let ready = opened.is_ok() && checks.navidrome.answers();
        self.reach = match ready {
            true => Reach::Ready,
            false => Reach::No,
        };
        updates.push(Update::Ready {
            ready,
            muse: ready && self.has_muse(),
        });
        if opened.is_err() {
            return updates;
        }
        if !checks.navidrome.answers() {
            let why = match &self.file {
                // Its address is not known. One known from before is: then the server says.
                SettingsFile::Unread(why) if self.settings.get().navidrome.url.is_empty() => {
                    settings_unread(why)
                }
                _ => self.navidrome_says(&checks.navidrome).to_string(),
            };
            // A first start greets: what is said of the key store stays beside it.
            let greets = why == NO_NAVIDROME_SET_UP && self.file == SettingsFile::Read;
            self.standing = match greets && self.keyless {
                true => NO_KEY_STORE.to_string(),
                false => why.clone(),
            };
            updates.push(Update::Trouble(self.said()));
            if self.live_again.take().is_some() {
                log::info!("the internet radio does not come back: {why}");
            }
            self.run_headphones_waiting();
            self.answer_waiting_finds(&why);
            updates.extend(self.book.give_up(&why, Some(Kind::Find)));
            self.covers.give_up(&why);
            return updates;
        }
        self.standing.clear();
        // The window took its trouble away as it asked.
        if !self.unsaved.is_empty() {
            updates.push(Update::Trouble(self.said()));
        }
        self.run_waiting();
        self.tune_in_again();
        updates
    }

    /// The sentence for a Navidrome that does not answer.
    fn navidrome_says(&self, check: &Check) -> &'static str {
        match check {
            // A first start: the window greets and shows no banner of it.
            Check::Off | Check::Failed(Problem::Missing) => NO_NAVIDROME_SET_UP,
            // The empty password is why.
            Check::Failed(Problem::Rejected)
                if self.keyless && self.settings.get().navidrome.password.is_empty() =>
            {
                NO_KEY_STORE
            }
            Check::Failed(Problem::Rejected) => REFUSED,
            _ => NO_NAVIDROME,
        }
    }

    /// Opens the player over the one settings value; the servers are not asked here.
    fn open(&mut self, muse: Muse) -> Result<(), String> {
        self.silence();
        // Only the first opening counts: after a failed one there is no music hours later.
        let handover = self.handover.take();
        let player = match self.origin {
            Origin::Servers => self.open_servers(muse),
            #[cfg(feature = "demo")]
            Origin::Demo => self.open_demo(),
        };
        let player = match player {
            Ok(player) => player,
            Err(why) => {
                // Loads wait for the player: say why it is not there.
                let why = why.to_string();
                self.standing = format!("{NO_PLAYER}: {why}");
                self.pending.push(Update::Trouble(self.standing.clone()));
                self.pending.extend(self.book.give_up(&self.standing, None));
                self.covers.give_up(&self.standing);
                return Err(why);
            }
        };
        if let Some(file) = &self.queue_file {
            player.keep_queue(file.clone());
        }
        player.haptics(self.haptics);
        if let Some(note) = handover {
            handover::carry_on(&player, &note);
            self.live_again = note.on_air;
        }
        self.player = Some(player);
        self.heed_headphones();
        Ok(())
    }

    pub(crate) fn has_muse(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|player| player.library().has_audiomuse())
    }

    pub(crate) fn with_player(&self, act: impl FnOnce(&Player)) {
        if let Some(player) = &self.player {
            act(player);
        }
    }

    fn library(&self) -> Option<Library> {
        self.player.as_ref().map(|player| player.library().clone())
    }

    pub(crate) fn poll(&mut self) -> Vec<Update> {
        let happened = self.happened();
        self.with_later_ids(happened)
    }

    /// What there is to tell since the last poll.
    fn happened(&mut self) -> Vec<Update> {
        let mut updates = std::mem::take(&mut self.pending);
        updates.extend(self.covers.take_updates());
        while let Ok(arrived) = self.loads.1.try_recv() {
            updates.extend(self.take(arrived));
        }
        updates.extend(self.hear_bus());
        updates.extend(self.marks.take_update());
        updates.extend(self.presets_news());
        updates.extend(self.head_turned());
        let Some(player) = &self.player else {
            self.sounding = false;
            self.keep_awake(None);
            return updates;
        };

        if let Some((levels, wave)) = levels(player, self.wave) {
            updates.push(tell::counted(&mut self.beats, levels));
            updates.extend(wave.map(Update::Wave));
        }
        let mut titles = Vec::new();
        let mut sounds_changed = false;
        for event in player.events().try_iter() {
            match event {
                Event::Failed { song, why } => {
                    updates.push(Update::Trouble(format!("{}: {why}", song.title)))
                }
                Event::Trouble(why) => updates.push(Update::Trouble(why)),
                Event::DeviceSound | Event::HeadMiddle => sounds_changed = true,
                Event::Title { radio, name, title } => {
                    let heading = Heading { radio, name, title };
                    titles.extend(self.herald.title(heading, Instant::now()));
                }
                _ => {}
            }
        }
        if sounds_changed {
            updates.extend(self.keep_sound());
        }
        let Some(player) = &self.player else {
            return updates;
        };
        for heading in &titles {
            self.show_title(heading);
        }
        if self.last_status.elapsed() >= STATUS_EVERY {
            self.last_status = Instant::now();
            let now = player.status();
            self.sounding = on_air::sounds(&now);
            if !Arc::ptr_eq(&self.queue, &now.queue) {
                self.queue = now.queue.clone();
                updates.push(live(Live::Queue, views::queue(&now.queue).to_string()));
            }
            if !Arc::ptr_eq(&self.begun, &now.begun) {
                self.begun = now.begun.clone();
                updates.push(live(Live::Begun, views::begun(&now.begun).to_string()));
            }
            let mut status = views::status(&now);
            status["devices"] = views::devices(&player.devices());
            #[cfg(feature = "demo")]
            crate::demo_speaker::show(&mut status, crate::demo_speaker::name().as_deref());
            updates.push(live(Live::Status, status.to_string()));
            self.refresh_playing();
            self.tell_bus(&now);
            self.herald(&now);
            self.herald_held(&now, Instant::now());
            self.plays_on(&now, Instant::now());
            self.keep_awake(Some(&now));
        }
        updates
    }

    pub(crate) fn sounding(&self) -> bool {
        self.sounding
    }

    /// For a test of the service: an update as if `poll` had made it.
    #[cfg(test)]
    pub(crate) fn owe(&mut self, update: Update) {
        self.pending.push(update);
    }

    /// Keeps what a finished load brought and turns it into updates.
    fn take(&mut self, arrived: Arrived) -> Vec<Update> {
        let (ticket, loaded) = match arrived {
            Arrived::Load(ticket, loaded) => (ticket, loaded),
            other => return self.take_other(other),
        };
        let mut told = self.keep(ticket, loaded);
        self.book.done(ticket.id);
        // Its window is gone: what it does is done, nobody is told. Only that a change to a
        // playlist was lost the person must still hear.
        if self.book.disowned(ticket) {
            let write = ticket.kind == Kind::ToPlaylist;
            told.retain(|update| write && matches!(update, Update::Trouble(_)));
        }
        told
    }

    /// Keeps what the load of `ticket` brought; the updates its window would be told.
    fn keep(&mut self, ticket: Ticket, loaded: Loaded) -> Vec<Update> {
        if self.book.overtaken(ticket) {
            return vec![tell::loaded(ticket, Outcome::Replaced)];
        }
        let loaded = match self.void(ticket, &loaded) || self.unwanted(ticket) {
            true => Ok(Brought::refused()),
            false => loaded,
        };
        let brought = match loaded {
            Ok(brought) => brought,
            Err(why) => {
                let trouble = Update::Trouble(why.clone());
                return vec![trouble, tell::loaded(ticket, Outcome::Failed(why))];
            }
        };

        self.marks.loaded(ticket.id, &brought.said);
        self.remember_all(brought.songs);
        let mut told = brought.told;
        match brought.then {
            Then::Nothing => {}
            Then::KeepSounds(sounds) => self.sounds = sounds,
            Then::StartRadio(seeds) => self.start_radio(&seeds),
            // No guests: they would break the order just worked out.
            Then::PlayOrder(ids) => {
                self.play_from(&ids, 0, After::Next, Guests::Never);
                self.hold_back(ticket.id);
            }
            Then::Tune(station, pool) => self.with_player(|player| player.tune(station, pool)),
            Then::TuneLive(radio) => {
                self.with_player(|player| player.tune_live(radio));
                self.hold_back(ticket.id);
            }
            Then::LiveBack(radio) => {
                self.with_player(|player| player.tune_live_back(radio));
                self.hold_back(ticket.id);
            }
            Then::TuneListed(station, place) => {
                self.with_player(|player| player.tune_listed(&station, place));
                self.hold_back(ticket.id);
            }
            Then::ListedBack(station, place) => {
                self.with_player(|player| player.tune_listed_back(&station, place));
                self.hold_back(ticket.id);
            }
            Then::TellKept => told = Some(self.told_kept()),
        }
        let mut updates: Vec<Update> = told.into_iter().collect();
        updates.push(tell::loaded(ticket, brought.outcome));
        updates
    }

    /// What is no load of a page: checks, covers, marks.
    fn take_other(&mut self, arrived: Arrived) -> Vec<Update> {
        match arrived {
            Arrived::Read(found) => {
                self.read_anew(*found);
                // Now, not at the next poll: the answer may be here already.
                std::mem::take(&mut self.pending)
            }
            // An earlier start asked; its answer may be about another address.
            Arrived::Checked(check, _) if check != self.checks => Vec::new(),
            Arrived::Checked(_, checks) => self.checked(checks),
            Arrived::ServerWays(check) if check != self.checks => Vec::new(),
            Arrived::ServerWays(_) => {
                self.servers["serverWays"] = true.into();
                vec![self.connection(self.servers.clone())]
            }
            Arrived::Cover(done) => self.covers.arrived(done).into_iter().collect(),
            Arrived::Marked(done) => {
                let refused = self.marks.done(done, self.book.last());
                refused.into_iter().collect()
            }
            Arrived::Playing(check, asked, song) => {
                if check == self.checks {
                    self.marks.playing(asked, &song);
                }
                Vec::new()
            }
            Arrived::Own(ticket, why, hits) => self.own_found(ticket, why, *hits),
            Arrived::Load(..) => Vec::new(),
        }
    }

    fn remember_all(&mut self, songs: Vec<Song>) {
        for song in songs {
            self.songs.insert(song.id.clone(), song);
        }
    }

    /// Runs `load` in the background; its result arrives in `poll`; waits for the player.
    /// Returns the id its report carries.
    fn spawn(&mut self, kind: Kind, load: impl FnOnce(Library) -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(kind);
        for replaced in self.book.wait(ticket, Box::new(load)) {
            self.pending.push(tell::loaded(replaced, Outcome::Replaced));
        }
        if let Some(why) = self.book.no_player() {
            let failed = Outcome::Failed(why.to_string());
            self.pending.push(tell::loaded(ticket, failed));
            return ticket.id;
        }
        self.run_waiting();
        ticket.id
    }

    /// As `spawn`, for a load that needs no library: it runs at once, also without a
    /// player, such as the one that failed to open on the chosen output.
    fn spawn_now(&mut self, kind: Kind, load: impl FnOnce() -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(kind);
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Load(ticket, load()));
        });
        ticket.id
    }

    /// Starts the waiting loads once a player is open.
    fn run_waiting(&mut self) {
        let Some(library) = self.library() else {
            return;
        };
        self.covers.open(library.clone());
        for (ticket, load) in self.book.take_waiting() {
            let (library, results) = (library.clone(), self.loads.0.clone());
            std::thread::spawn(move || {
                let _ = results.send(Arrived::Load(ticket, load(library)));
            });
        }
    }

    /// The URL of a cover picture if this session loaded it, else "" and a load that reports once.
    pub(crate) fn cover(&mut self, id: &str, size: i32) -> String {
        self.covers.ask(id, size)
    }

    /// A song QML named: one it has seen, else asked of the library (blocking, rare).
    fn song(&mut self, id: &str) -> Option<Song> {
        self.find(id).ok()
    }

    /// The player is not open yet, and nothing has kept it from opening.
    fn opening(&self) -> bool {
        self.player.is_none() && self.book.no_player().is_none()
    }

    /// As `song`, with the reason when there is none.
    fn find(&mut self, id: &str) -> Result<Song, String> {
        if let Some(song) = self.songs.get(id) {
            return Ok(song.clone());
        }
        let library = self.library().ok_or(NO_PLAYER)?;
        let song = library.song(id).map_err(|why| why.to_string())?;
        self.songs.insert(id.to_string(), song.clone());
        Ok(song)
    }

    /// The mode's own sound, see `Player::ambience`.
    pub(crate) fn ambience(&mut self, mode: &str, fade_s: f32) {
        // Turned off it brings nothing: a station still loading may come.
        let on = |player: &Player| player.settings().ambience;
        if self.player.as_ref().is_some_and(on) {
            self.book.covered();
        }
        self.with_player(|player| player.ambience(mode, fade_s));
    }

    /// `parts`: [{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high,
    /// highpass, lowpass}}] of catalog songs; all but `id` may be left out (a looping,
    /// flat voice at full level). Unknown ids are left out.
    pub(crate) fn scene(&mut self, parts: &[Value], fade_s: f32) {
        self.book.covered();
        let parts: Vec<Part> = parts
            .iter()
            .filter_map(|value| Some(part(self.song(value["id"].as_str()?)?, value)))
            .collect();
        self.with_player(|player| player.scene(parts, fade_s));
    }
}

/// The latest levels since the last poll, and how many beats came with them; with them the
/// latest samples, if `feed` asks.
fn levels(player: &Player, feed: Feed) -> Option<(Levels, Option<Wave>)> {
    let mut latest = None;
    let mut beats = 0;
    for levels in player.levels().try_iter() {
        beats += i32::from(levels.beat);
        latest = Some(levels);
    }
    let levels = latest?;
    let wave = (feed == Feed::On).then(|| Wave {
        rate: levels.rate,
        samples: levels.wave.as_flattened().to_vec(),
    });
    let spectrum: Vec<f64> = levels
        .spectrum
        .iter()
        .map(|v| (f64::from(*v) * 100.0).round() / 100.0)
        .collect();
    let levels = Levels {
        level: f64::from(levels.level),
        low: f64::from(levels.low),
        mid: f64::from(levels.mid),
        high: f64::from(levels.high),
        beats,
        spectrum: Json::new(json!(spectrum).to_string()),
    };
    Some((levels, wave))
}

fn origin() -> Origin {
    #[cfg(feature = "demo")]
    if std::env::args().any(|arg| arg == "--demo") {
        return Origin::Demo;
    }
    Origin::Servers
}

#[cfg(test)]
mod tests;
