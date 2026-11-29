//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::{
    Album, AlbumOrder, Chooser, Event, Library, List, Player, Radio, Settings, Shuffle, Song,
    Sound, Start, catalog,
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
    player: Option<Player>,
    songs: HashMap<String, Song>,
    sounds: Vec<Sound>,
    loads: (Sender<Loaded>, Receiver<Loaded>),
    /// Updates made outside `poll`, handed out by the next one.
    pending: Vec<Update>,
    last_status: Instant,
}

impl Core {
    pub(crate) fn new() -> Core {
        let origin = origin();
        let settings = match origin {
            Origin::Servers => Settings::load(&klang_player::settings_path()).unwrap_or_default(),
            #[cfg(feature = "demo")]
            Origin::Demo => Settings::default(),
        };
        Core {
            origin,
            settings,
            player: None,
            songs: HashMap::new(),
            sounds: Vec::new(),
            loads: channel(),
            pending: Vec::new(),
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
            Origin::Demo => demo_player(&settings),
        };
        self.player = Some(player.map_err(|e| e.to_string())?);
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
            status["devices"] = views::devices(player.haptik().as_deref());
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
            | Loaded::Described(Err(why)) => Update::Trouble(why),
        };
        vec![update, Update::Busy(String::new())]
    }

    fn remember<'a>(&mut self, songs: impl Iterator<Item = &'a Song>) {
        for song in songs {
            self.songs.insert(song.id.clone(), song.clone());
        }
    }

    /// Runs `load` in the background; its result arrives in `poll`.
    fn spawn(&mut self, what: &str, load: impl FnOnce(Library) -> Loaded + Send + 'static) {
        let Some(library) = self.library() else {
            return;
        };
        self.pending.push(Update::Busy(what.to_string()));
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let _ = results.send(load(library));
        });
    }

    pub(crate) fn load_catalog(&mut self, count: usize) {
        self.spawn("catalog", move |library| {
            Loaded::Catalog(library.catalog(count).map_err(|e| e.to_string()))
        });
    }

    pub(crate) fn load_shelf(&mut self, order: &str, count: usize) {
        let order = album_order(order);
        self.spawn("shelf", move |library| {
            Loaded::Shelf(library.shelf(order, count).map_err(|e| e.to_string()))
        });
    }

    pub(crate) fn load_history(&mut self) {
        self.spawn("history", |library| Loaded::History(Ok(history(&library))));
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
        let chooser: Box<dyn Chooser> = Box::new(List::new(songs));
        self.with_player(|player| player.start(first, Some(chooser), start(fade)));
    }

    pub(crate) fn queue_list(&mut self, ids: &[String]) {
        let songs: Vec<Song> = ids.iter().filter_map(|id| self.song(id)).collect();
        self.with_player(|player| player.choose(List::new(songs)));
    }

    pub(crate) fn fade_to(&mut self, id: &str, fade: f64) {
        let Some(song) = self.song(id) else {
            return;
        };
        let chooser: Box<dyn Chooser> = match self.has_muse() {
            true => Box::new(Radio),
            false => Box::new(Shuffle),
        };
        self.with_player(|player| player.start(song, Some(chooser), start(fade)));
    }

    pub(crate) fn blend(&mut self, a: &str, b: &str, ratio: f32) {
        let (Some(a), Some(b)) = (self.song(a), self.song(b)) else {
            return;
        };
        self.with_player(|player| player.blend(a, b, ratio));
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

    pub(crate) fn settings_json(&self) -> String {
        serde_json::to_value(&self.settings)
            .unwrap_or(Value::Null)
            .to_string()
    }

    /// Sets one value by its path ("output.volume"); `value` is JSON ("0.5", "\"smart\"").
    /// Sound and mix apply at once; servers, device and layout on the next start.
    pub(crate) fn set_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        let value: Value = serde_json::from_str(value).map_err(|e| format!("{key}: {e}"))?;
        let mut tree = serde_json::to_value(&self.settings).map_err(|e| e.to_string())?;
        let pointer = format!("/{}", key.replace('.', "/"));
        let slot = tree
            .pointer_mut(&pointer)
            .ok_or_else(|| format!("no setting {key}"))?;
        *slot = value;
        self.settings = serde_json::from_value(tree).map_err(|e| format!("{key}: {e}"))?;

        let settings = self.settings.clone();
        self.with_player(|player| {
            player.set_volume(settings.output.volume);
            player.set_dsp(settings.dsp.clone());
            player.set_mix(settings.mix.clone());
        });
        match self.origin {
            Origin::Servers => self.settings.save(&klang_player::settings_path()),
            #[cfg(feature = "demo")]
            Origin::Demo => Ok(()),
        }
    }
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
fn history(library: &Library) -> Value {
    let shares = library.history();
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
    Value::from(rows)
}

fn origin() -> Origin {
    #[cfg(feature = "demo")]
    if std::env::args().any(|arg| arg == "--demo") {
        return Origin::Demo;
    }
    Origin::Servers
}

/// The demo library from the synced world, with its own cache.
#[cfg(feature = "demo")]
fn demo_player(settings: &Settings) -> Result<Player, klang_player::Error> {
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
    let cache = klang_player::cache_dir().with_file_name("klang-demo");
    let library = Library::demo(&world, &cache).map_err(klang_player::Error::Library)?;
    // Test runs play into a silent device: KLANG_DEVICE=alsa:null.
    let mut settings = settings.clone();
    settings.output.device = std::env::var("KLANG_DEVICE")
        .ok()
        .or(settings.output.device);
    Player::with_library(settings, library, cache)
}
