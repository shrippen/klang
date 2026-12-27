//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::{
    AlbumOrder, Begun, Event, Haptics, KeyStore, Library, LibraryError, Muse, Part, Player, Queue,
    Settings, SettingsCell, Song, Sound, today,
};
use klang_wire::{Feed, Json, Levels, Live, Update, Wave};
use serde_json::{Value, json};

use klang_player::connect::{self, Check, Checks};

use crate::icons;
use crate::mpris::Mpris;
use crate::note::Note;
use crate::panel::Panel;
use crate::views::{self, ArtistPage};

mod albums;
mod brought;
mod covers;
mod handover;
mod herald;
mod later;
mod loads;
mod marks;
mod opening;
mod outputs;
mod playlists;
mod queue;
mod radio;
mod remote;
mod repeat;
mod scene;
mod settings;
mod sleep;
mod sounds;
mod station;
mod tell;
mod window;

use albums::album_order;
use brought::{Brought, Loaded, Then};
use covers::Covers;
use herald::Herald;
#[cfg(all(test, feature = "demo"))]
pub(crate) use herald::Window;
use loads::{Book, Kind, Outcome, Ticket};
use marks::Marks;
#[cfg(any(test, feature = "testing"))]
pub use opening::Scratch;
use opening::Whose;
#[cfg(test)]
pub(crate) use queue::After;
use scene::part;
use settings::settings_unread;
pub(crate) use tell::live;
use window::Reach;

/// Songs on an artist's page under "popular".
const TOP_SONGS: usize = 10;
/// How often the status goes to QML.
const STATUS_EVERY: Duration = Duration::from_millis(100);
/// Said on every page while Navidrome does not answer; the settings name the reason.
const NO_NAVIDROME: &str = "Navidrome does not answer; see the settings";
/// Said on every page, with the reason, when the player could not open.
const NO_PLAYER: &str = "The player did not open";
/// Said on every page while no Navidrome is set up.
const NO_NAVIDROME_SET_UP: &str = "Navidrome is not set up; see the settings";

/// What the background threads hand to `poll`.
enum Arrived {
    Load(Ticket, Loaded),
    /// Of which `connect`, and what it found.
    Checked(u32, Checks),
    Cover(covers::Done),
    Marked(marks::Done),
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
    /// Why the settings file could not be read. Then it is kept as it is, for the owner
    /// to repair, and not overwritten with the defaults.
    unreadable: Option<String>,
    player: Option<Player>,
    songs: HashMap<String, Song>,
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
    /// Server checks started so far; only the newest counts.
    checks: u32,
    reach: Reach,
    last_status: Instant,
    /// Whether a song was heard when the status was last read.
    sounding: bool,
    /// The note of the klangd this one replaced, until the first player opens.
    handover: Option<Note>,
    /// At rest without a window; told to each player that opens.
    haptics: Haptics,
    /// Beats heard so far: the window is told the running total.
    beats: i32,
    /// Whether a display of the window reads the samples; off without a window.
    wave: Feed,
    /// The queue QML was last told.
    queue: Arc<Queue>,
    /// The queues laid aside QML was last told.
    begun: Arc<Vec<Begun>>,
}

impl Core {
    pub(crate) fn new() -> Core {
        let mut core = Core::at(klang_player::settings_path(), KeyStore::System);
        core.whose = Whose::Person;
        core.mpris = Some(Mpris::open());
        core.panel = Some(Panel::open(icons::write(&core.cache_dir())));
        core.herald = Herald::open();
        if core.origin == Origin::Servers {
            core.queue_file = Some(klang_player::queue_path());
        }
        core
    }

    /// With the settings read from `settings_file`, the secrets kept in `key_store`.
    fn at(settings_file: PathBuf, key_store: KeyStore) -> Core {
        let origin = origin();
        let mut pending = Vec::new();
        let mut unreadable = None;
        let settings = match origin {
            Origin::Servers => Settings::load(&settings_file, key_store).unwrap_or_else(|why| {
                pending.push(Update::Trouble(settings_unread(&why)));
                unreadable = Some(why);
                Settings::default()
            }),
            #[cfg(feature = "demo")]
            Origin::Demo => Settings::default(),
        };
        let loads = channel();
        Core {
            origin,
            whose: Whose::Test,
            settings: SettingsCell::new(settings),
            settings_file,
            queue_file: None,
            key_store,
            unreadable,
            player: None,
            songs: HashMap::new(),
            sounds: Vec::new(),
            covers: Covers::new(loads.0.clone()),
            marks: Marks::new(loads.0.clone()),
            refreshed: None,
            mpris: None,
            panel: None,
            herald: Herald::default(),
            checks: 0,
            reach: Reach::No,
            loads,
            pending,
            book: Book::default(),
            last_status: Instant::now(),
            sounding: false,
            handover: None,
            haptics: Haptics::Rest,
            beats: 0,
            wave: Feed::Off,
            queue: Arc::default(),
            begun: Arc::default(),
        }
    }

    /// Asks each server in the background; the player opens once Navidrome answers.
    /// The demo opens at once.
    pub(crate) fn connect(&mut self) {
        self.player = None;
        self.book.hope();
        self.covers.reset();
        self.marks.reset();
        self.refreshed = None;
        self.hush_bus();
        self.checks += 1;
        if self.origin != Origin::Servers {
            let opened = self.open(Muse::Ask);
            if opened.is_ok() {
                self.run_waiting();
            }
            self.pending.push(live(
                Live::Connection,
                views::demo_checks(opened.as_ref().err()).to_string(),
            ));
            self.reach = match opened {
                Ok(()) => Reach::Ready,
                Err(_) => Reach::No,
            };
            self.pending.push(Update::Ready {
                ready: opened.is_ok(),
                muse: self.has_muse(),
            });
            return;
        }
        self.reach = Reach::Checking;
        self.pending
            .push(live(Live::Connection, views::checking().to_string()));
        self.pending.push(Update::Ready {
            ready: false,
            muse: false,
        });

        let (settings, results) = (self.settings.get(), self.loads.0.clone());
        let check = self.checks;
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Checked(check, connect::check(&settings)));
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
        let mut updates = vec![live(
            Live::Connection,
            views::checks(&checks, opened.as_ref().err()).to_string(),
        )];
        // Ready means the player is open and Navidrome answered, as it always has.
        let ready = opened.is_ok() && checks.navidrome == Check::Ok;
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
        if checks.navidrome != Check::Ok {
            // An unreadable settings file has said why already.
            let why = match &self.unreadable {
                Some(file) => settings_unread(file),
                None => {
                    let why = match checks.navidrome {
                        Check::Off => NO_NAVIDROME_SET_UP,
                        _ => NO_NAVIDROME,
                    };
                    updates.push(Update::Trouble(why.to_string()));
                    why.to_string()
                }
            };
            updates.extend(self.book.give_up(&why));
            self.covers.give_up(&why);
            return updates;
        }
        self.run_waiting();
        updates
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
                self.pending
                    .push(Update::Trouble(format!("{NO_PLAYER}: {why}")));
                let gave_up = self.book.give_up(&format!("{NO_PLAYER}: {why}"));
                self.pending.extend(gave_up);
                self.covers.give_up(&format!("{NO_PLAYER}: {why}"));
                return Err(why);
            }
        };
        if let Some(file) = &self.queue_file {
            player.keep_queue(file.clone());
        }
        player.haptics(self.haptics);
        if let Some(note) = handover {
            handover::carry_on(&player, note);
        }
        self.player = Some(player);
        Ok(())
    }

    /// Connects the haptics to the address in the settings; the answer is the problem, if any.
    pub(crate) fn connect_haptik(&self) -> Option<String> {
        let player = self.player.as_ref()?;
        player.connect_haptik(&self.settings.get().haptik.url).err()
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
        let Some(player) = &self.player else {
            self.sounding = false;
            return updates;
        };

        if let Some((levels, wave)) = levels(player, self.wave) {
            updates.push(tell::counted(&mut self.beats, levels));
            updates.extend(wave.map(Update::Wave));
        }
        for event in player.events().try_iter() {
            match event {
                Event::Failed { song, why } => {
                    updates.push(Update::Trouble(format!("{}: {why}", song.title)))
                }
                Event::Trouble(why) => updates.push(Update::Trouble(why)),
                _ => {}
            }
        }
        if self.last_status.elapsed() >= STATUS_EVERY {
            self.last_status = Instant::now();
            let now = player.status();
            self.sounding = now.song.is_some() && !now.paused;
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
            updates.push(live(Live::Status, status.to_string()));
            self.refresh_playing();
            self.tell_bus(&now);
            self.herald(&now);
            self.plays_on(&now, Instant::now());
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
        let brought = match loaded {
            Ok(brought) => brought,
            Err(why) => {
                let trouble = Update::Trouble(why.clone());
                return vec![trouble, tell::loaded(ticket, Outcome::Failed(why))];
            }
        };

        self.marks.loaded(ticket.id, &brought.said);
        self.remember_all(brought.songs);
        match brought.then {
            Then::Nothing => {}
            Then::KeepSounds(sounds) => self.sounds = sounds,
            Then::StartRadio(seeds) => self.start_radio(&seeds),
            Then::Tune(station, pool) => self.with_player(|player| player.tune(station, pool)),
        }
        let mut updates: Vec<Update> = brought.told.into_iter().collect();
        updates.push(tell::loaded(ticket, brought.outcome));
        updates
    }

    /// What is no load of a page: checks, covers, marks.
    fn take_other(&mut self, arrived: Arrived) -> Vec<Update> {
        match arrived {
            // An earlier start asked; its answer may be about another address.
            Arrived::Checked(check, _) if check != self.checks => Vec::new(),
            Arrived::Checked(_, checks) => self.checked(checks),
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

    pub(crate) fn load_catalog(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Catalog, move |library| {
            let catalog = library.catalog(count).map(Brought::catalog);
            catalog.map_err(|e| e.to_string())
        })
    }

    /// The same with a song QML has seen among them; an unknown id is left out.
    pub(crate) fn load_catalog_with(&mut self, count: usize, id: &str) -> i32 {
        let Some(song) = self.songs.get(id).cloned() else {
            return self.load_catalog(count);
        };
        self.spawn(Kind::Catalog, move |library| {
            let catalog = library.catalog_with(count, song).map(Brought::catalog);
            catalog.map_err(|e| e.to_string())
        })
    }

    /// The sounds of songs QML has seen, into the catalog; unknown ids are left out.
    pub(crate) fn load_sounds(&mut self, ids: &[String]) -> i32 {
        let songs: Vec<Song> = ids
            .iter()
            .filter_map(|id| self.songs.get(id).cloned())
            .collect();
        self.spawn(Kind::Catalog, move |library| {
            let sounds = library.sounds(songs).map(Brought::catalog);
            sounds.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_shelf(&mut self, order: &str, count: usize) -> i32 {
        let order = album_order(order);
        self.spawn(Kind::Shelf, move |library| {
            let shelf = library.shelf(order, count).map(Brought::shelf);
            shelf.map_err(|e| e.to_string())
        })
    }

    /// One album by its id, into the shelf.
    pub(crate) fn load_album(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Album, move |library| album_by_id(&library, &id))
    }

    pub(crate) fn load_history(&mut self) -> i32 {
        self.spawn(Kind::History, |library| {
            library.heard().map(Brought::history)
        })
    }

    /// What was heard from `from` up to `to`, Unix seconds.
    pub(crate) fn load_heard(&mut self, from: i64, to: i64, named: usize) -> i32 {
        self.spawn(Kind::Heard, move |library| {
            library.look_back(from, to, named).map(Brought::heard)
        })
    }

    pub(crate) fn describe(&mut self, text: &str, count: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Describe, move |library| {
            let songs = library.describe(&text, count).map(Brought::described);
            songs.map_err(|e| e.to_string())
        })
    }

    /// Songs, albums and artists for what was typed, up to `limit` of each.
    pub(crate) fn load_found(&mut self, text: &str, limit: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Find, move |library| {
            let hits = library.search(&text, limit).map(Brought::found);
            hits.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_artist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Artist, move |library| {
            artist_page(&library, &id).map(Brought::artist)
        })
    }

    /// The person's playlists, smart ones too.
    pub(crate) fn load_playlists(&mut self) -> i32 {
        self.spawn(Kind::Playlists, move |library| {
            let lists = library.playlists().map(Brought::playlists);
            lists.map_err(|e| e.to_string())
        })
    }

    pub(crate) fn load_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Playlist, move |library| {
            let page = library.playlist(&id).map(Brought::playlist);
            page.map_err(|e| e.to_string())
        })
    }

    /// Today's three albums to put on.
    pub(crate) fn load_picks(&mut self) -> i32 {
        self.spawn(Kind::Picks, move |library| {
            let picks = library.picks(today()).map(Brought::picks);
            picks.map_err(|e| e.to_string())
        })
    }

    /// `count` albums each: heard last, added last.
    pub(crate) fn load_lately(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Lately, move |library| {
            let albums = |order| library.albums(order, count, 0).map_err(|e| e.to_string());
            let heard = albums(AlbumOrder::Recent);
            let both = heard.and_then(|heard| Ok((heard, albums(AlbumOrder::Newest)?)));
            both.map(Brought::lately)
        })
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
            self.book.chosen();
        }
        self.with_player(|player| player.ambience(mode, fade_s));
    }

    /// `parts`: [{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high,
    /// highpass, lowpass}}] of catalog songs; all but `id` may be left out (a looping,
    /// flat voice at full level). Unknown ids are left out.
    pub(crate) fn scene(&mut self, parts: &[Value], fade_s: f32) {
        self.book.chosen();
        let parts: Vec<Part> = parts
            .iter()
            .filter_map(|value| Some(part(self.song(value["id"].as_str()?)?, value)))
            .collect();
        self.with_player(|player| player.scene(parts, fade_s));
    }
}

/// An artist with albums; the info and top songs are extras: a server that lacks them must
/// not fail the page. They are asked side by side, since Navidrome may fetch the info from
/// Last.fm first: the page waits for the slower of the two, at most one call's time-out.
fn artist_page(library: &Library, id: &str) -> Result<ArtistPage, String> {
    let (artist, albums) = library.artist(id).map_err(|e| e.to_string())?;
    let (info, top) = std::thread::scope(|scope| {
        let info = scope.spawn(|| library.artist_info(id).unwrap_or_default());
        let top = library
            .top_songs(&artist.name, TOP_SONGS)
            .unwrap_or_default();
        (info.join().unwrap_or_default(), top)
    });

    Ok(ArtistPage {
        artist,
        albums,
        info,
        top,
    })
}

/// An album from the library by its id, whatever its place in any list.
/// An album the server no longer has is an empty shelf, not a failure: the mode says "gone".
fn album_by_id(library: &Library, id: &str) -> Loaded {
    match library.album(id) {
        Ok(album) => Ok(Brought::shelf(vec![album])),
        Err(LibraryError::NotFound) => Ok(Brought::shelf(Vec::new())),
        Err(e) => Err(e.to_string()),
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
