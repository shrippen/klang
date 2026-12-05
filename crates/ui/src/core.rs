//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::{
    Album, AlbumOrder, Chooser, Ending, Event, KeyStore, Library, LibraryError, List, Part, Place,
    Player, Position, Radio, Settings, SettingsCell, Shuffle, Song, Sound, Start, Strip, catalog,
};
use serde_json::{Value, json};

use klang_player::connect::{self, Check, Checks};

use crate::views;

mod loads;

use loads::{Book, Kind, Outcome, Report, Ticket};

/// How often the status goes to QML.
const STATUS_EVERY: Duration = Duration::from_millis(100);
/// Said on every page while Navidrome does not answer; the settings name the reason.
const NO_NAVIDROME: &str = "Navidrome does not answer; see the settings";
/// Said on every page, with the reason, when the player could not open.
const NO_PLAYER: &str = "The player did not open";
/// Said on every page while no Navidrome is set up.
const NO_NAVIDROME_SET_UP: &str = "Navidrome is not set up; see the settings";

/// Said when the settings file could not be read, with the reason.
fn settings_unread(why: &str) -> String {
    format!("Settings file not read: {why}")
}

/// What follows a list that `play_list` plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum After {
    /// Songs that sound alike.
    Next,
    /// Nothing: the music ends with the list.
    Stop,
}

impl After {
    /// QML's word; anything but "stop" goes on.
    pub(crate) fn parse(word: &str) -> After {
        match word {
            "stop" => After::Stop,
            _ => After::Next,
        }
    }
}

/// What `poll` hands to the QObject.
pub(crate) enum Update {
    Status(String),
    Levels {
        level: f64,
        low: f64,
        mid: f64,
        high: f64,
        beats: i32,
        spectrum: String,
    },
    Catalog(String),
    Shelf(String),
    History(String),
    Described(String),
    Trouble(String),
    /// How each server answered: see `views::checks`.
    Connection(String),
    /// A load ended: its one report.
    Loaded(Report),
    /// The player is open; AudioMuse-AI is part of it.
    Ready {
        ready: bool,
        muse: bool,
    },
}

/// A load that finished in the background.
enum Loaded {
    Catalog(Result<Vec<Sound>, String>),
    Shelf(Result<Vec<(Album, Vec<Song>)>, String>),
    History(Result<Value, String>),
    Described(Result<Vec<Song>, String>),
}

/// What the background threads hand to `poll`.
enum Arrived {
    Load(Ticket, Loaded),
    Checked(Checks),
}

/// Whether the library may use AudioMuse-AI.
#[derive(Clone, Copy, PartialEq)]
enum MuseUse {
    Yes,
    No,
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
    /// The one settings value, shared with the player once it is open.
    settings: SettingsCell,
    settings_file: PathBuf,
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
    last_status: Instant,
}

impl Core {
    pub(crate) fn new() -> Core {
        Core::at(klang_player::settings_path(), KeyStore::System)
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
        Core {
            origin,
            settings: SettingsCell::new(settings),
            settings_file,
            key_store,
            unreadable,
            player: None,
            songs: HashMap::new(),
            sounds: Vec::new(),
            loads: channel(),
            pending,
            book: Book::default(),
            last_status: Instant::now(),
        }
    }

    /// Asks each server in the background; the player opens once Navidrome answers.
    /// The demo opens at once.
    pub(crate) fn connect(&mut self) {
        self.player = None;
        self.book.hope();
        if self.origin != Origin::Servers {
            let opened = self.open(MuseUse::Yes);
            if opened.is_ok() {
                self.run_waiting();
            }
            self.pending.push(Update::Connection(
                views::demo_checks(opened.as_ref().err()).to_string(),
            ));
            self.pending.push(Update::Ready {
                ready: opened.is_ok(),
                muse: self.has_muse(),
            });
            return;
        }
        self.pending
            .push(Update::Connection(views::checking().to_string()));
        self.pending.push(Update::Ready {
            ready: false,
            muse: false,
        });

        let (settings, results) = (self.settings.get(), self.loads.0.clone());
        std::thread::spawn(move || {
            let _ = results.send(Arrived::Checked(connect::check(&settings)));
        });
    }

    /// The checks are in: open the player, without AudioMuse-AI if that did not answer.
    /// Loads run if Navidrome answered, else they fail with the reason.
    fn checked(&mut self, checks: Checks) -> Vec<Update> {
        let muse = match checks.audiomuse {
            Check::Ok => MuseUse::Yes,
            _ => MuseUse::No,
        };
        let opened = self.open(muse);
        let mut updates = vec![Update::Connection(
            views::checks(&checks, opened.as_ref().err()).to_string(),
        )];
        // Ready means the player is open and Navidrome answered, as it always has.
        let ready = opened.is_ok() && checks.navidrome == Check::Ok;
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
            return updates;
        }
        self.run_waiting();
        updates
    }

    /// Opens the player over the one settings value; the servers are not asked here.
    fn open(&mut self, muse: MuseUse) -> Result<(), String> {
        let player = match self.origin {
            Origin::Servers => self.open_servers(muse),
            #[cfg(feature = "demo")]
            Origin::Demo => Player::demo(&self.settings),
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
                return Err(why);
            }
        };
        self.player = Some(player);
        Ok(())
    }

    /// A library over the servers in the settings, AudioMuse-AI only if `muse` says so.
    fn open_servers(&self, muse: MuseUse) -> Result<Player, klang_player::Error> {
        let mut settings = self.settings.get();
        if muse == MuseUse::No {
            settings.audiomuse.url.clear();
        }
        let cache = klang_player::cache_dir();
        let library = Library::open(&settings, &cache).map_err(klang_player::Error::Library)?;
        Player::with_library(self.settings.clone(), library, cache)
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
        let mut updates = std::mem::take(&mut self.pending);
        while let Ok(arrived) = self.loads.1.try_recv() {
            updates.extend(self.take(arrived));
        }
        let Some(player) = &self.player else {
            return updates;
        };

        updates.extend(levels(player));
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
            let mut status = views::status(&player.status());
            status["devices"] = views::devices(&player.devices());
            updates.push(Update::Status(status.to_string()));
        }
        updates
    }

    /// Keeps the songs of a finished load and turns it into updates.
    fn take(&mut self, arrived: Arrived) -> Vec<Update> {
        let (ticket, loaded) = match arrived {
            Arrived::Checked(checks) => return self.checked(checks),
            Arrived::Load(ticket, loaded) => (ticket, loaded),
        };
        let outcome = loaded.outcome();
        let update = match loaded {
            Loaded::Catalog(Ok(sounds)) => {
                self.remember(sounds.iter().map(|sound| &sound.song));
                let json = Value::from(sounds.iter().map(views::sound).collect::<Vec<_>>());
                self.sounds = sounds;
                Update::Catalog(json.to_string())
            }
            Loaded::Shelf(Ok(shelf)) => {
                self.remember(shelf.iter().flat_map(|(_, songs)| songs));
                let json = Value::from(
                    shelf
                        .iter()
                        .map(|(album, songs)| views::album(album, songs))
                        .collect::<Vec<_>>(),
                );
                Update::Shelf(json.to_string())
            }
            Loaded::History(Ok(json)) => Update::History(json.to_string()),
            Loaded::Described(Ok(songs)) => {
                self.remember(songs.iter());
                let json = Value::from(songs.iter().map(views::song).collect::<Vec<_>>());
                Update::Described(json.to_string())
            }
            Loaded::Catalog(Err(why))
            | Loaded::Shelf(Err(why))
            | Loaded::History(Err(why))
            | Loaded::Described(Err(why)) => {
                return vec![Update::Trouble(why), Report::update(ticket, outcome)];
            }
        };
        vec![update, Report::update(ticket, outcome)]
    }

    fn remember<'a>(&mut self, songs: impl Iterator<Item = &'a Song>) {
        for song in songs {
            self.songs.insert(song.id.clone(), song.clone());
        }
    }

    /// Runs `load` in the background; its result arrives in `poll`; waits for the player.
    /// Returns the id its report carries.
    fn spawn(&mut self, kind: Kind, load: impl FnOnce(Library) -> Loaded + Send + 'static) -> i32 {
        let ticket = self.book.ticket(kind);
        for replaced in self.book.wait(ticket, Box::new(load)) {
            self.pending
                .push(Report::update(replaced, Outcome::Replaced));
        }
        if let Some(why) = self.book.no_player() {
            let failed = Outcome::Failed(why.to_string());
            self.pending.push(Report::update(ticket, failed));
            return ticket.id;
        }
        self.run_waiting();
        ticket.id
    }

    /// Starts the waiting loads once a player is open.
    fn run_waiting(&mut self) {
        let Some(library) = self.library() else {
            return;
        };
        for (ticket, load) in self.book.take_waiting() {
            let (library, results) = (library.clone(), self.loads.0.clone());
            std::thread::spawn(move || {
                let _ = results.send(Arrived::Load(ticket, load(library)));
            });
        }
    }

    pub(crate) fn load_catalog(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Catalog, move |library| {
            Loaded::Catalog(library.catalog(count).map_err(|e| e.to_string()))
        })
    }

    /// The sounds of songs QML has seen, into the catalog; unknown ids are left out.
    pub(crate) fn load_sounds(&mut self, ids: &[String]) -> i32 {
        let songs: Vec<Song> = ids
            .iter()
            .filter_map(|id| self.songs.get(id).cloned())
            .collect();
        self.spawn(Kind::Catalog, move |library| {
            Loaded::Catalog(library.sounds(songs).map_err(|e| e.to_string()))
        })
    }

    pub(crate) fn load_shelf(&mut self, order: &str, count: usize) -> i32 {
        let order = album_order(order);
        self.spawn(Kind::Shelf, move |library| {
            Loaded::Shelf(library.shelf(order, count).map_err(|e| e.to_string()))
        })
    }

    /// One album by its id, into the shelf.
    pub(crate) fn load_album(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Album, move |library| album_by_id(&library, &id))
    }

    pub(crate) fn load_history(&mut self) -> i32 {
        self.spawn(Kind::History, |library| Loaded::History(history(&library)))
    }

    pub(crate) fn describe(&mut self, text: &str, count: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Describe, move |library| {
            Loaded::Described(library.describe(&text, count).map_err(|e| e.to_string()))
        })
    }

    /// A song QML named: one it has seen, else asked of the library (blocking, rare).
    fn song(&mut self, id: &str) -> Option<Song> {
        if let Some(song) = self.songs.get(id) {
            return Some(song.clone());
        }
        let song = self.library()?.song(id).ok()?;
        self.songs.insert(id.to_string(), song.clone());
        Some(song)
    }

    pub(crate) fn play_list(&mut self, ids: &[String], fade: f64, after: After) {
        let mut songs: Vec<Song> = ids.iter().filter_map(|id| self.song(id)).collect();
        if songs.is_empty() {
            self.with_player(|player| player.stop());
            return;
        }
        let first = songs.remove(0);
        let list = List::new(songs);
        // Next: after the list the music goes on with what sounds alike. Stop: it ends.
        let chooser: Box<dyn Chooser> = match after {
            After::Next => Box::new(list.then(self.carry_on())),
            After::Stop => Box::new(list),
        };
        self.with_player(|player| player.start(first, Some(chooser), start(fade)));
    }

    pub(crate) fn queue_list(&mut self, ids: &[String]) {
        let songs: Vec<Song> = ids.iter().filter_map(|id| self.song(id)).collect();
        let carry_on = self.carry_on();
        self.with_player(|player| player.choose(List::new(songs).then(carry_on)));
    }

    /// What plays when a mode's own choice runs out: alike songs, or any without AudioMuse.
    fn carry_on(&self) -> Box<dyn Chooser> {
        match self.has_muse() {
            true => Box::new(Radio),
            false => Box::new(Shuffle),
        }
    }

    pub(crate) fn fade_to(&mut self, id: &str, fade: f64) {
        let Some(song) = self.song(id) else {
            return;
        };
        let chooser = self.carry_on();
        self.with_player(|player| player.start(song, Some(chooser), start(fade)));
    }

    /// `parts`: [{id, gain, start, once, place: {x, y, z}, strip: {bass, mid, high,
    /// highpass, lowpass}}] of catalog songs; all but `id` may be left out (a looping,
    /// flat voice at full level). Unknown ids are left out.
    pub(crate) fn scene(&mut self, parts: &[Value], fade_s: f32) {
        let parts: Vec<Part> = parts
            .iter()
            .filter_map(|value| Some(part(self.song(value["id"].as_str()?)?, value)))
            .collect();
        self.with_player(|player| player.scene(parts, fade_s));
    }

    pub(crate) fn nearest(&self, valence: f32, energy: f32, skip: &[String]) -> String {
        catalog::nearest(&self.sounds, valence, energy, skip)
            .map(|sound| sound.song.id.clone())
            .unwrap_or_default()
    }

    pub(crate) fn nearest_many(
        &self,
        valence: f32,
        energy: f32,
        bpm: f32,
        count: usize,
        skip: &[String],
    ) -> String {
        let tempo = match bpm > 0.0 {
            true => catalog::Tempo::Near(bpm),
            false => catalog::Tempo::Ignored,
        };
        let found: Vec<Value> =
            catalog::nearest_many(&self.sounds, valence, energy, tempo, count, skip)
                .into_iter()
                .map(|(sound, dist)| json!({"id": sound.song.id, "dist": dist}))
                .collect();
        json!(found).to_string()
    }

    pub(crate) fn by_tempo(&self, bpm: f32, skip: &[String]) -> String {
        catalog::by_tempo(&self.sounds, bpm, skip)
            .map(|sound| sound.song.id.clone())
            .unwrap_or_default()
    }

    pub(crate) fn bridge_path(&self, from: &str, to: &str, steps: usize) -> String {
        let find = |id: &str| self.sounds.iter().find(|sound| sound.song.id == id);
        let (Some(from), Some(to)) = (find(from), find(to)) else {
            return "[]".into();
        };
        let ids: Vec<String> = catalog::bridge(&self.sounds, from, to, steps)
            .into_iter()
            .map(|sound| sound.song.id)
            .collect();
        json!(ids).to_string()
    }

    /// Catalog songs laid along an energy arc to fill `seconds`, as a JSON array of
    /// `{id, at, len, cut}`.
    pub(crate) fn fill_plan(&self, seconds: f32, arc: &[f32]) -> String {
        let plan: Vec<Value> = catalog::fill(&self.sounds, seconds, arc)
            .into_iter()
            .map(|slot| json!({"id": slot.sound.song.id, "at": slot.at, "len": slot.len, "cut": slot.cut}))
            .collect();
        json!(plan).to_string()
    }

    /// The settings for the settings page, secrets included: they never go to the file,
    /// so they are not in the settings' own JSON.
    pub(crate) fn settings_json(&self) -> String {
        let settings = self.settings.get();
        let mut tree = serde_json::to_value(&settings).unwrap_or(Value::Null);
        tree["navidrome"]["password"] = json!(settings.navidrome.password);
        tree["audiomuse"]["token"] = json!(settings.audiomuse.token);
        tree.to_string()
    }

    /// Sets one value by its path ("output.volume"); `value` is JSON ("0.5", "\"smart\"").
    /// The player applies what changed at once; servers, device and layout on the next start.
    /// Without a player the value is set in the cell alone.
    pub(crate) fn set_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        let settings = apply(&self.settings.get(), key, value)?;
        match &self.player {
            Some(player) => player.set(settings),
            None => self.settings.set(settings),
        }
        if let Some(why) = &self.unreadable {
            return Err(format!("Settings not saved, file not read: {why}"));
        }
        match self.origin {
            Origin::Servers => self.settings.save(&self.settings_file, self.key_store),
            #[cfg(feature = "demo")]
            Origin::Demo => Ok(()),
        }
    }
}

/// The setting path of the Navidrome password and of the AudioMuse-AI token.
const PASSWORD: &str = "navidrome.password";
const TOKEN: &str = "audiomuse.token";

/// `settings` with the value at `key` ("output.volume") set to `value` (JSON). The secrets
/// are not in the settings' JSON (they never go to the file): they are set by name, and
/// every other change keeps them.
fn apply(settings: &Settings, key: &str, value: &str) -> Result<Settings, String> {
    let value: Value = serde_json::from_str(value).map_err(|e| format!("{key}: {e}"))?;
    let mut changed = settings.clone();
    let text = || {
        value
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{key}: not text"))
    };
    match key {
        PASSWORD => changed.navidrome.password = text()?,
        TOKEN => changed.audiomuse.token = text()?,
        _ => {
            let mut tree = serde_json::to_value(settings).map_err(|e| e.to_string())?;
            let pointer = format!("/{}", key.replace('.', "/"));
            let slot = tree
                .pointer_mut(&pointer)
                .ok_or_else(|| format!("no setting {key}"))?;
            *slot = value;
            let made: Settings = serde_json::from_value(tree).map_err(|e| format!("{key}: {e}"))?;
            changed = made.with_secrets_of(settings);
        }
    }
    Ok(changed)
}

/// An album from the library by its id, whatever its place in any list.
/// An album the server no longer has is an empty shelf, not a failure: the mode says "gone".
fn album_by_id(library: &Library, id: &str) -> Loaded {
    Loaded::Shelf(match library.album(id) {
        Ok(album) => Ok(vec![album]),
        Err(LibraryError::NotFound) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    })
}

fn start(fade: f64) -> Start {
    if fade > 0.0 {
        Start::Fade(fade)
    } else {
        Start::Cut
    }
}

fn album_order(order: &str) -> AlbumOrder {
    match order {
        "recent" => AlbumOrder::Recent,
        "newest" => AlbumOrder::Newest,
        "random" => AlbumOrder::Random,
        "starred" => AlbumOrder::Starred,
        "name" => AlbumOrder::AlphabeticalByName,
        _ => AlbumOrder::Frequent,
    }
}

/// The latest levels since the last poll, and how many beats came with them.
fn levels(player: &Player) -> Option<Update> {
    let mut latest = None;
    let mut beats = 0;
    for levels in player.levels().try_iter() {
        beats += i32::from(levels.beat);
        latest = Some(levels);
    }
    let levels = latest?;
    let spectrum: Vec<f64> = levels
        .spectrum
        .iter()
        .map(|v| (f64::from(*v) * 100.0).round() / 100.0)
        .collect();
    Some(Update::Levels {
        level: f64::from(levels.level),
        low: f64::from(levels.low),
        mid: f64::from(levels.mid),
        high: f64::from(levels.high),
        beats,
        spectrum: json!(spectrum).to_string(),
    })
}

/// The history with album names: one album request per album heard.
fn history(library: &Library) -> Result<Value, String> {
    let shares = library.history()?;
    let mut names: HashMap<String, (String, String)> = HashMap::new();
    let rows: Vec<Value> = shares
        .iter()
        .map(|share| {
            let (album, artist) = names
                .entry(share.album_id.clone())
                .or_insert_with(|| library.album(&share.album_id).map(|(album, _)| (album.name, album.artist)).unwrap_or_default())
                .clone();
            json!({"year": share.year, "albumId": share.album_id, "album": album, "artist": artist, "hours": share.hours})
        })
        .collect();
    Ok(Value::from(rows))
}

fn origin() -> Origin {
    #[cfg(feature = "demo")]
    if std::env::args().any(|arg| arg == "--demo") {
        return Origin::Demo;
    }
    Origin::Servers
}

/// A part of `song` as `value` says; what it leaves out makes a looping, flat voice at
/// full level.
fn part(song: Song, value: &Value) -> Part {
    let ending = match value["once"].as_bool() {
        Some(true) => Ending::Once,
        _ => Ending::Loop,
    };
    Part {
        song,
        gain: value["gain"].as_f64().unwrap_or(1.0) as f32,
        start_s: value["start"].as_f64().unwrap_or(0.0),
        ending,
        place: place(&value["place"]),
        strip: strip(&value["strip"]),
    }
}

/// `{x, y, z}` in metres (the listener faces +y, +x is right); missing: flat.
fn place(value: &Value) -> Place {
    if !value.is_object() {
        return Place::Flat;
    }
    let metres = |axis: &str| value[axis].as_f64().unwrap_or(0.0) as f32;
    Place::At(Position {
        x: metres("x"),
        y: metres("y"),
        z: metres("z"),
    })
}

/// `{bass, mid, high}` in dB, `highpass`, `lowpass` in Hz; missing: neutral.
fn strip(value: &Value) -> Strip {
    let db = |band: &str| value[band].as_f64().unwrap_or(0.0) as f32;
    let hz = |pass: &str| value[pass].as_f64().map(|hz| hz as f32);
    Strip {
        bass_db: db("bass"),
        mid_db: db("mid"),
        high_db: db("high"),
        highpass_hz: hz("highpass"),
        lowpass_hz: hz("lowpass"),
    }
}

#[cfg(test)]
mod tests;
