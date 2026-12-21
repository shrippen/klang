//! The Rust side of the app: the player, the songs QML has seen, and loads that run in the
//! background. Knows nothing of Qt; `app.rs` turns its updates into properties.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use klang_player::history::Heard;
use klang_player::{
    Album, AlbumOrder, Artist, Begun, Event, Hits, KeyStore, Library, LibraryError, Lyrics, Muse,
    Part, Player, Playlist, Queue, Reason, Settings, SettingsCell, Song, Sound, catalog, today,
};
use serde_json::{Value, json};

use klang_player::connect::{self, Check, Checks};

use crate::mpris::Mpris;
use crate::views;

mod covers;
mod loads;
mod marks;
mod queue;
mod remote;
mod scene;
mod settings;

pub(crate) use queue::After;

use covers::Covers;
use loads::{Book, Kind, Outcome, Report, Ticket};
use marks::Marks;
use scene::part;
use settings::settings_unread;

/// How often the status goes to QML.
const STATUS_EVERY: Duration = Duration::from_millis(100);
/// Said on every page while Navidrome does not answer; the settings name the reason.
const NO_NAVIDROME: &str = "Navidrome does not answer; see the settings";
/// Said on every page, with the reason, when the player could not open.
const NO_PLAYER: &str = "The player did not open";
/// Said on every page while no Navidrome is set up.
const NO_NAVIDROME_SET_UP: &str = "Navidrome is not set up; see the settings";

/// What searching and browsing the library brought, as JSON.
pub(crate) enum Browse {
    Found(String),
    Albums(String),
    Artist(String),
    Playlists(String),
    Playlist(String),
    Picks(String),
    Lately(String),
    Lyrics(String),
    /// Hearts and stars changed: see `Marks::take_update`.
    Marks(String),
}

/// What `poll` hands to the QObject.
pub(crate) enum Update {
    Status(String),
    /// The queue changed: see `views::queue`.
    Queue(String),
    /// The queues laid aside changed: see `views::begun`.
    Begun(String),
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
    Browse(Browse),
    Trouble(String),
    /// How each server answered: see `views::checks`.
    Connection(String),
    /// A load ended: its one report.
    Loaded(Report),
    /// A cover load ended: `url` is "" when it failed.
    Cover {
        id: String,
        size: u32,
        url: String,
    },
    /// The player is open; AudioMuse-AI is part of it.
    Ready {
        ready: bool,
        muse: bool,
    },
    Bus(Bus),
}

/// What came over the session bus and concerns QML.
pub(crate) enum Bus {
    /// The settings as they are now.
    Settings(String),
    Raise,
    Quit,
}

/// A load that finished in the background.
enum Loaded {
    Catalog(Result<Vec<Sound>, String>),
    Shelf(Result<Vec<(Album, Vec<Song>)>, String>),
    History(Result<Vec<Heard>, String>),
    Described(Result<Vec<Song>, String>),
    Found(Result<Hits, String>),
    Albums(Result<Vec<Album>, String>),
    Artist(Result<(Artist, Vec<Album>), String>),
    Playlists(Result<Vec<Playlist>, String>),
    Playlist(Result<(Playlist, Vec<Song>), String>),
    Picks(Result<Vec<(Reason, Album)>, String>),
    /// The albums heard last and those added last.
    Lately(Result<(Vec<Album>, Vec<Album>), String>),
    /// Of which song, and its words.
    Lyrics(Result<(String, Lyrics), String>),
}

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
    /// Server checks started so far; only the newest counts.
    checks: u32,
    last_status: Instant,
    /// The queue QML was last told.
    queue: Arc<Queue>,
    /// The queues laid aside QML was last told.
    begun: Arc<Vec<Begun>>,
}

/// The output that plays to nowhere.
#[cfg(test)]
const SILENT_DEVICE: &str = "alsa:null";

impl Core {
    pub(crate) fn new() -> Core {
        let mut core = Core::at(klang_player::settings_path(), KeyStore::System);
        core.mpris = Some(Mpris::open());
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
            checks: 0,
            loads,
            pending,
            book: Book::default(),
            last_status: Instant::now(),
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
            self.covers.give_up(&why);
            return updates;
        }
        self.run_waiting();
        updates
    }

    /// Opens the player over the one settings value; the servers are not asked here.
    fn open(&mut self, muse: Muse) -> Result<(), String> {
        // A test run plays into the silent device, whatever the test says: never on the
        // machine's sound card.
        #[cfg(test)]
        {
            let mut settings = self.settings.get();
            settings.output.device = Some(SILENT_DEVICE.to_string());
            self.settings.set(settings);
        }

        let player = match self.origin {
            Origin::Servers => Player::open(self.settings.clone(), muse),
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
                self.covers.give_up(&format!("{NO_PLAYER}: {why}"));
                return Err(why);
            }
        };
        if let Some(file) = &self.queue_file {
            player.keep_queue(file.clone());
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
        let mut updates = std::mem::take(&mut self.pending);
        updates.extend(self.covers.take_updates());
        while let Ok(arrived) = self.loads.1.try_recv() {
            updates.extend(self.take(arrived));
        }
        updates.extend(self.hear_bus());
        updates.extend(self.marks.take_update());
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
            let now = player.status();
            if !Arc::ptr_eq(&self.queue, &now.queue) {
                self.queue = now.queue.clone();
                updates.push(Update::Queue(views::queue(&now.queue).to_string()));
            }
            if !Arc::ptr_eq(&self.begun, &now.begun) {
                self.begun = now.begun.clone();
                updates.push(Update::Begun(views::begun(&now.begun).to_string()));
            }
            let mut status = views::status(&now);
            status["devices"] = views::devices(&player.devices());
            updates.push(Update::Status(status.to_string()));
            self.refresh_playing();
            self.tell_bus(&now);
        }
        updates
    }

    /// Keeps the songs of a finished load and turns it into updates.
    fn take(&mut self, arrived: Arrived) -> Vec<Update> {
        let (ticket, loaded) = match arrived {
            Arrived::Load(ticket, loaded) => (ticket, loaded),
            other => return self.take_other(other),
        };
        if self.book.overtaken(ticket) {
            return vec![Report::update(ticket, Outcome::Replaced)];
        }
        self.marks.loaded(ticket.id, &loaded);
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
            Loaded::History(Ok(rows)) => {
                let songs = rows.iter().filter_map(|row| row.album.as_ref().ok());
                self.remember(songs.flat_map(|found| found.tracks.iter()));
                Update::History(views::history(&rows).to_string())
            }
            Loaded::Described(Ok(songs)) => {
                self.remember(songs.iter());
                let json = Value::from(songs.iter().map(views::song).collect::<Vec<_>>());
                Update::Described(json.to_string())
            }
            Loaded::Found(Ok(hits)) => {
                self.remember(hits.songs.iter());
                Update::Browse(Browse::Found(views::hits(&hits).to_string()))
            }
            Loaded::Albums(Ok(albums)) => {
                Update::Browse(Browse::Albums(views::albums(&albums).to_string()))
            }
            Loaded::Artist(Ok((artist, albums))) => Update::Browse(Browse::Artist(
                views::artist_page(&artist, &albums).to_string(),
            )),
            Loaded::Playlists(Ok(lists)) => {
                Update::Browse(Browse::Playlists(views::playlists(&lists).to_string()))
            }
            Loaded::Playlist(Ok((list, songs))) => self.playlist_update(&list, &songs),
            Loaded::Picks(Ok(picks)) => {
                Update::Browse(Browse::Picks(views::picks(&picks).to_string()))
            }
            Loaded::Lately(Ok((heard, added))) => {
                Update::Browse(Browse::Lately(views::lately(&heard, &added).to_string()))
            }
            Loaded::Lyrics(Ok((id, lyrics))) => {
                Update::Browse(Browse::Lyrics(views::lyrics(&id, &lyrics).to_string()))
            }
            Loaded::Catalog(Err(why))
            | Loaded::Shelf(Err(why))
            | Loaded::History(Err(why))
            | Loaded::Described(Err(why))
            | Loaded::Found(Err(why))
            | Loaded::Albums(Err(why))
            | Loaded::Artist(Err(why))
            | Loaded::Playlists(Err(why))
            | Loaded::Playlist(Err(why))
            | Loaded::Picks(Err(why))
            | Loaded::Lately(Err(why))
            | Loaded::Lyrics(Err(why)) => {
                return vec![Update::Trouble(why), Report::update(ticket, outcome)];
            }
        };
        vec![update, Report::update(ticket, outcome)]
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
        self.spawn(Kind::History, |library| Loaded::History(library.heard()))
    }

    pub(crate) fn describe(&mut self, text: &str, count: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Describe, move |library| {
            Loaded::Described(library.describe(&text, count).map_err(|e| e.to_string()))
        })
    }

    /// Songs, albums and artists for what was typed, up to `limit` of each.
    pub(crate) fn load_found(&mut self, text: &str, limit: usize) -> i32 {
        let text = text.to_string();
        self.spawn(Kind::Find, move |library| {
            Loaded::Found(library.search(&text, limit).map_err(|e| e.to_string()))
        })
    }

    /// `count` albums from the one at `offset` on, without their songs.
    pub(crate) fn load_albums(&mut self, order: &str, count: usize, offset: usize) -> i32 {
        let order = album_order(order);
        self.spawn(Kind::Albums, move |library| {
            let albums = library.albums(order, count, offset);
            Loaded::Albums(albums.map_err(|e| e.to_string()))
        })
    }

    pub(crate) fn load_artist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Artist, move |library| {
            Loaded::Artist(library.artist(&id).map_err(|e| e.to_string()))
        })
    }

    /// The person's playlists, smart ones too.
    pub(crate) fn load_playlists(&mut self) -> i32 {
        self.spawn(Kind::Playlists, move |library| {
            Loaded::Playlists(library.playlists().map_err(|e| e.to_string()))
        })
    }

    pub(crate) fn load_playlist(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Playlist, move |library| {
            Loaded::Playlist(library.playlist(&id).map_err(|e| e.to_string()))
        })
    }

    /// Today's three albums to put on.
    pub(crate) fn load_picks(&mut self) -> i32 {
        self.spawn(Kind::Picks, move |library| {
            Loaded::Picks(library.picks(today()).map_err(|e| e.to_string()))
        })
    }

    /// `count` albums each: heard last, added last.
    pub(crate) fn load_lately(&mut self, count: usize) -> i32 {
        self.spawn(Kind::Lately, move |library| {
            let albums = |order| library.albums(order, count, 0).map_err(|e| e.to_string());
            let heard = albums(AlbumOrder::Recent);
            Loaded::Lately(heard.and_then(|heard| Ok((heard, albums(AlbumOrder::Newest)?))))
        })
    }

    pub(crate) fn load_lyrics(&mut self, id: &str) -> i32 {
        let id = id.to_string();
        self.spawn(Kind::Lyrics, move |library| {
            let lyrics = library.lyrics(&id).map_err(|e| e.to_string());
            Loaded::Lyrics(lyrics.map(|lyrics| (id, lyrics)))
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

/// `years:1990:1999` is the albums of that span, else a name as below.
fn album_order(order: &str) -> AlbumOrder {
    if let Some(span) = order.strip_prefix("years:") {
        let years = span.split_once(':');
        let years = years.and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        if let Some((from, to)) = years {
            return AlbumOrder::Years(from, to);
        }
    }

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

fn origin() -> Origin {
    #[cfg(feature = "demo")]
    if std::env::args().any(|arg| arg == "--demo") {
        return Origin::Demo;
    }
    Origin::Servers
}

#[cfg(test)]
mod tests;
