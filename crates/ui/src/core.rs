//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::{
    Album, AlbumOrder, Chooser, Ending, Event, KeyStore, Library, LibraryError, List, Part, Place,
    Player, Position, Radio, Settings, Shuffle, Song, Sound, Start, Strip, Voice, catalog,
};
use serde_json::{Value, json};

use klang_player::connect::{self, Check, Checks};

use crate::views;

/// How often the status goes to QML.
const STATUS_EVERY: Duration = Duration::from_millis(100);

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
    Busy(String),
    /// The load that went wrong ("history", "album", …); empty when a new one starts.
    Failed(String),
    Trouble(String),
    /// How each server answered: see `views::checks`.
    Connection(String),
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
    Checked(Checks),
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
    settings: Settings,
    settings_file: PathBuf,
    /// Where the secrets are kept: the system's key store, in tests memory.
    key_store: KeyStore,
    /// Why the settings file could not be read. Then it is kept as it is, for the owner
    /// to repair, and not overwritten with the defaults.
    unreadable: Option<String>,
    player: Option<Player>,
    songs: HashMap<String, Song>,
    sounds: Vec<Sound>,
    loads: (Sender<Loaded>, Receiver<Loaded>),
    /// Updates made outside `poll`, handed out by the next one.
    pending: Vec<Update>,
    /// Loads asked for before the player opened; they run when it does.
    waiting: Vec<Box<dyn FnOnce(Library) -> Loaded + Send>>,
    /// The load running now, named as in `Busy`.
    loading: String,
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
                pending.push(Update::Trouble(format!("Settings file not read: {why}")));
                unreadable = Some(why);
                Settings::default()
            }),
            #[cfg(feature = "demo")]
            Origin::Demo => Settings::default(),
        };
        Core {
            origin,
            settings,
            settings_file,
            key_store,
            unreadable,
            player: None,
            songs: HashMap::new(),
            sounds: Vec::new(),
            loads: channel(),
            pending,
            waiting: Vec::new(),
            loading: String::new(),
            last_status: Instant::now(),
        }
    }

    /// Asks each server in the background; the player opens once Navidrome answers.
    /// The demo opens at once.
    pub(crate) fn connect(&mut self) {
        self.player = None;
        if self.origin != Origin::Servers {
            let opened = self.open(self.settings.clone());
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

        let (settings, results) = (self.settings.clone(), self.loads.0.clone());
        std::thread::spawn(move || {
            let _ = results.send(Loaded::Checked(connect::check(&settings)));
        });
    }

    /// The checks are in: open the player if Navidrome answered, without AudioMuse-AI if
    /// that did not.
    fn checked(&mut self, checks: Checks) -> Vec<Update> {
        if checks.navidrome != Check::Ok {
            return vec![Update::Connection(views::checks(&checks, None).to_string())];
        }
        let mut settings = self.settings.clone();
        if checks.audiomuse != Check::Ok {
            settings.audiomuse.url.clear();
        }
        let opened = self.open(settings);
        vec![
            Update::Connection(views::checks(&checks, opened.as_ref().err()).to_string()),
            Update::Ready {
                ready: opened.is_ok(),
                muse: self.has_muse(),
            },
        ]
    }

    fn open(&mut self, settings: Settings) -> Result<(), String> {
        let player = match self.origin {
            Origin::Servers => Player::open(settings),
            #[cfg(feature = "demo")]
            Origin::Demo => Player::demo(&settings),
        };
        self.player = Some(player.map_err(|e| e.to_string())?);
        self.run_waiting();
        Ok(())
    }

    /// Connects the haptics to the address in the settings; the answer is the problem, if any.
    pub(crate) fn connect_haptik(&self) -> Option<String> {
        let player = self.player.as_ref()?;
        player.connect_haptik(&self.settings.haptik.url).err()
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
        while let Ok(loaded) = self.loads.1.try_recv() {
            updates.extend(self.take(loaded));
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
    fn take(&mut self, loaded: Loaded) -> Vec<Update> {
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
            Loaded::Checked(checks) => return self.checked(checks),
            Loaded::Described(Ok(songs)) => {
                self.remember(songs.iter());
                let json = Value::from(songs.iter().map(views::song).collect::<Vec<_>>());
                Update::Described(json.to_string())
            }
            Loaded::Catalog(Err(why))
            | Loaded::Shelf(Err(why))
            | Loaded::History(Err(why))
            | Loaded::Described(Err(why)) => {
                let failed = Update::Failed(self.loading.clone());
                return vec![Update::Trouble(why), failed, Update::Busy(String::new())];
            }
        };
        vec![update, Update::Busy(String::new())]
    }

    fn remember<'a>(&mut self, songs: impl Iterator<Item = &'a Song>) {
        for song in songs {
            self.songs.insert(song.id.clone(), song.clone());
        }
    }

    /// Runs `load` in the background; its result arrives in `poll`; waits for the player.
    fn spawn(&mut self, what: &str, load: impl FnOnce(Library) -> Loaded + Send + 'static) {
        self.loading = what.to_string();
        self.pending.push(Update::Failed(String::new()));
        self.pending.push(Update::Busy(what.to_string()));
        self.waiting.push(Box::new(load));
        self.run_waiting();
    }

    /// Starts the waiting loads once a player is open.
    fn run_waiting(&mut self) {
        let Some(library) = self.library() else {
            return;
        };
        for load in std::mem::take(&mut self.waiting) {
            let (library, results) = (library.clone(), self.loads.0.clone());
            std::thread::spawn(move || {
                let _ = results.send(load(library));
            });
        }
    }

    pub(crate) fn load_catalog(&mut self, count: usize) {
        self.spawn("catalog", move |library| {
            Loaded::Catalog(library.catalog(count).map_err(|e| e.to_string()))
        });
    }

    /// The sounds of songs QML has seen, into the catalog; unknown ids are left out.
    pub(crate) fn load_sounds(&mut self, ids: &[String]) {
        let songs: Vec<Song> = ids
            .iter()
            .filter_map(|id| self.songs.get(id).cloned())
            .collect();
        self.spawn("catalog", move |library| {
            Loaded::Catalog(library.sounds(songs).map_err(|e| e.to_string()))
        });
    }

    pub(crate) fn load_shelf(&mut self, order: &str, count: usize) {
        let order = album_order(order);
        self.spawn("shelf", move |library| {
            Loaded::Shelf(library.shelf(order, count).map_err(|e| e.to_string()))
        });
    }

    /// One album by its id, into the shelf.
    pub(crate) fn load_album(&mut self, id: &str) {
        let id = id.to_string();
        self.spawn("album", move |library| album_by_id(&library, &id));
    }

    pub(crate) fn load_history(&mut self) {
        self.spawn("history", |library| Loaded::History(history(&library)));
    }

    pub(crate) fn describe(&mut self, text: &str, count: usize) {
        let text = text.to_string();
        self.spawn("describe", move |library| {
            Loaded::Described(library.describe(&text, count).map_err(|e| e.to_string()))
        });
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

    pub(crate) fn play_list(&mut self, ids: &[String], fade: f64) {
        let mut songs: Vec<Song> = ids.iter().filter_map(|id| self.song(id)).collect();
        if songs.is_empty() {
            self.with_player(|player| player.stop());
            return;
        }
        let first = songs.remove(0);
        // After the list the music goes on with what sounds alike.
        let chooser: Box<dyn Chooser> = Box::new(List::new(songs).then(self.carry_on()));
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

    /// `voices`: [{id, gain, start}] of catalog songs; unknown ids are left out.
    pub(crate) fn voices(&mut self, voices: &[Value], fade_s: f32) {
        let voices: Vec<Voice> = voices
            .iter()
            .filter_map(|voice| {
                let song = self.song(voice["id"].as_str()?)?;
                let gain = voice["gain"].as_f64().unwrap_or(0.0) as f32;
                let start_s = voice["start"].as_f64().unwrap_or(0.0);
                Some(Voice {
                    song,
                    gain,
                    start_s,
                })
            })
            .collect();
        self.with_player(|player| player.voices(voices, fade_s));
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

    /// The settings for the settings page, secrets included: they never go to the file,
    /// so they are not in the settings' own JSON.
    pub(crate) fn settings_json(&self) -> String {
        let mut tree = serde_json::to_value(&self.settings).unwrap_or(Value::Null);
        tree["navidrome"]["password"] = json!(self.settings.navidrome.password);
        tree["audiomuse"]["token"] = json!(self.settings.audiomuse.token);
        tree.to_string()
    }

    /// Sets one value by its path ("output.volume"); `value` is JSON ("0.5", "\"smart\"").
    /// Sound and mix apply at once; servers, device and layout on the next start.
    pub(crate) fn set_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.settings = apply(&self.settings, key, value)?;

        let settings = self.settings.clone();
        self.with_player(|player| {
            player.set_volume(settings.output.volume);
            player.set_dsp(settings.dsp.clone());
            player.set_mix(settings.mix.clone());
        });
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
mod tests {
    use super::*;

    #[test]
    fn a_setting_changed_keeps_the_secrets() {
        let mut settings = Settings::default();
        settings.navidrome.password = "hunter2".into();
        settings.audiomuse.token = "t0ken".into();
        let changed = apply(&settings, "output.volume", "0.5").unwrap();
        assert_eq!(changed.output.volume, 0.5);
        assert_eq!(changed.navidrome.password, "hunter2");
        assert_eq!(changed.audiomuse.token, "t0ken");
    }

    #[test]
    fn the_password_is_set_like_any_setting() {
        let changed = apply(&Settings::default(), "navidrome.password", "\"hunter2\"").unwrap();
        assert_eq!(changed.navidrome.password, "hunter2");
        let changed = apply(&changed, "audiomuse.token", "\"t0ken\"").unwrap();
        assert_eq!(changed.audiomuse.token, "t0ken");
    }

    #[test]
    fn a_part_left_bare_is_a_looping_flat_voice_at_full_level() {
        let bare = part(Song::default(), &json!({"id": "a"}));
        assert_eq!(bare.gain, 1.0);
        assert_eq!(bare.ending, Ending::Loop);
        assert_eq!(bare.place, Place::Flat);
    }

    #[test]
    fn a_part_reads_its_place_and_strip() {
        let part = json!({"place": {"x": 1.5, "y": -2}, "strip": {"bass": 3, "lowpass": 800}});
        let at = Position {
            x: 1.5,
            y: -2.0,
            z: 0.0,
        };
        assert_eq!(place(&part["place"]), Place::At(at));
        let strip = strip(&part["strip"]);
        assert_eq!((strip.bass_db, strip.lowpass_hz), (3.0, Some(800.0)));
        assert_eq!(strip.highpass_hz, None);
        assert_eq!(place(&json!({})["place"]), Place::Flat);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("klang-core-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_broken_settings_file_is_reported_and_never_overwritten() {
        let dir = temp_dir("broken");
        let file = dir.join("settings.yaml");
        let broken = "navidrome: {url: http://x, password: hunter2\noutput: [";
        std::fs::write(&file, broken).unwrap();

        let mut core = Core::at(file.clone(), KeyStore::Memory);
        let reported = core.poll().into_iter().find_map(|update| match update {
            Update::Trouble(why) => Some(why),
            _ => None,
        });
        let saved = core.set_setting("output.volume", "0.5");
        let after = std::fs::read_to_string(&file).unwrap();
        let _ = std::fs::remove_dir_all(dir);

        let why = reported.expect("no trouble reported for a broken settings file");
        assert!(!why.contains("hunter2"), "secret in: {why}");
        assert!(saved.is_err());
        assert_eq!(after, broken);
    }

    #[test]
    fn a_missing_settings_file_is_fine_and_gets_written() {
        let dir = temp_dir("missing");
        let file = dir.join("settings.yaml");

        let mut core = Core::at(file.clone(), KeyStore::Memory);
        let trouble = core
            .poll()
            .into_iter()
            .any(|update| matches!(update, Update::Trouble(_)));
        let saved = core.set_setting("output.volume", "0.5");
        let exists = file.exists();
        let _ = std::fs::remove_dir_all(dir);

        assert!(!trouble);
        assert_eq!(saved, Ok(()));
        assert!(exists);
    }

    /// Keys the pages pass to `setSetting`, read from their QML.
    fn page_keys() -> Vec<String> {
        const PAGES: [&str; 2] = [
            include_str!("../qml/SettingsPage.qml"),
            include_str!("../qml/ModePage.qml"),
        ];
        const CALLS: [&str; 3] = ["page.set(\"", "page.get(\"", "setSetting(\""];

        let mut keys = Vec::new();
        for text in PAGES {
            for call in CALLS {
                for part in text.split(call).skip(1) {
                    let key = part.split('"').next().unwrap_or_default();
                    keys.push(key.to_string());
                }
            }
        }
        keys.sort();
        keys.dedup();
        keys
    }

    #[test]
    fn every_key_of_the_pages_is_a_setting() {
        let dir = temp_dir("keys");
        let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
        let keys = page_keys();
        assert!(keys.len() > 15, "found only {keys:?}");

        let tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
        let mut missing = Vec::new();
        for key in keys {
            let value = tree
                .pointer(&format!("/{}", key.replace('.', "/")))
                .cloned()
                .unwrap_or(Value::Null);
            if core.set_setting(&key, &value.to_string()).is_err() {
                missing.push(key);
            }
        }
        let _ = std::fs::remove_dir_all(dir);

        assert!(missing.is_empty(), "no such setting: {missing:?}");
    }

    /// An album far down the library is found by its id, not by a page of the list.
    #[cfg(feature = "demo")]
    #[test]
    fn an_album_is_loaded_by_its_id() {
        let dir = temp_dir("album");
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
        let library = Library::demo(&world, &dir).unwrap();

        const PAGE: usize = 3;
        let by_name = library
            .albums(AlbumOrder::AlphabeticalByName, usize::MAX, 0)
            .unwrap();
        assert!(by_name.len() > PAGE, "demo world too small");
        let last = by_name.last().unwrap().id.clone();
        let page = library.shelf(AlbumOrder::AlphabeticalByName, PAGE).unwrap();
        assert!(page.iter().all(|(album, _)| album.id != last));

        let loaded = album_by_id(&library, &last);
        let _ = std::fs::remove_dir_all(dir);

        let Loaded::Shelf(Ok(shelf)) = loaded else {
            panic!("album not loaded");
        };
        assert_eq!(shelf.len(), 1);
        assert_eq!(shelf[0].0.id, last);
        assert!(!shelf[0].1.is_empty());
    }

    #[cfg(feature = "demo")]
    #[test]
    fn an_unknown_album_loads_as_an_empty_shelf() {
        let dir = temp_dir("album-gone");
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
        let library = Library::demo(&world, &dir).unwrap();

        let loaded = album_by_id(&library, "no-such-album");
        let _ = std::fs::remove_dir_all(dir);

        let Loaded::Shelf(Ok(shelf)) = loaded else {
            panic!("a missing album must load as an empty shelf");
        };
        assert!(shelf.is_empty());
    }

    /// A load asked for before the player is open is answered once it opens.
    #[cfg(feature = "demo")]
    #[test]
    fn a_load_waits_for_the_player() {
        const TIMEOUT: Duration = Duration::from_secs(30);
        let dir = temp_dir("waits");
        let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
        core.origin = Origin::Demo;
        core.load_catalog(1);
        let busy = |u: &Update| matches!(u, Update::Busy(what) if what == "catalog");
        assert!(core.poll().iter().any(busy));

        core.connect();
        let start = Instant::now();
        let mut answered = false;
        while !answered && start.elapsed() < TIMEOUT {
            answered = core.poll().iter().any(|u| matches!(u, Update::Catalog(_)));
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(answered, "the catalog never came");
    }
}
