//! The names of every song, album and artist of one server and user, kept so that klang
//! searches itself (`find.rs`): in the background from the server, on disk for the next
//! start.
//!
//! ```text
//!  server ──pages, one after the other──▶ List ──▶ cache `names-1.yaml`
//!                                          │ ◀───── next start
//!  typed ──▶ find ──▶ own hits ──┐         │
//!  server ──search──▶ its hits ──┴▶ merge ──▶ Hits
//!  what the library hears later (hearts, stars, plays) lies over the list
//! ```
//! The file is YAML in its JSON form, as the radios' list is: it reads many times faster so.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use klang_navidrome::{Album, Artist, Hits, Mark, Markable, Song};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::find::{FIELDS, Index, Query};
use crate::kept;
use crate::settings::put;
use crate::source::Source;

/// Of the kept list. It goes up when a record means something else.
const VERSION: u32 = 1;
/// A list this old is fetched anew, also where the server tells of no scan.
const KEEP_FOR: Duration = Duration::from_secs(24 * 60 * 60);
/// How often it is looked whether the list is due.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// Songs, albums and artists asked for in one request.
const PAGE: usize = 500;
/// Of each kind no more are kept: a server that never ends must not fill the memory.
const MOST: usize = 500_000;
/// A larger file is not read: 200 000 songs are about a third of it.
const MOST_BYTES: u64 = 256 * 1024 * 1024;

/// What the list holds of its three kinds.
trait Listed: Serialize + DeserializeOwned + Clone {
    const KIND: Markable;

    fn id(&self) -> &str;
    /// Found by these, the name first.
    fn fields(&self) -> [&str; FIELDS];
    /// Heart, stars and, where it has them, plays.
    fn state(&mut self) -> (&mut bool, &mut u8, Option<&mut u32>);
}

impl Listed for Song {
    const KIND: Markable = Markable::Song;

    fn id(&self) -> &str {
        &self.id
    }

    fn fields(&self) -> [&str; FIELDS] {
        [&self.title, &self.artist, &self.album]
    }

    fn state(&mut self) -> (&mut bool, &mut u8, Option<&mut u32>) {
        (
            &mut self.starred,
            &mut self.rating,
            Some(&mut self.play_count),
        )
    }
}

impl Listed for Album {
    const KIND: Markable = Markable::Album;

    fn id(&self) -> &str {
        &self.id
    }

    fn fields(&self) -> [&str; FIELDS] {
        [&self.name, &self.artist, ""]
    }

    fn state(&mut self) -> (&mut bool, &mut u8, Option<&mut u32>) {
        (
            &mut self.starred,
            &mut self.rating,
            Some(&mut self.play_count),
        )
    }
}

impl Listed for Artist {
    const KIND: Markable = Markable::Artist;

    fn id(&self) -> &str {
        &self.id
    }

    fn fields(&self) -> [&str; FIELDS] {
        [&self.name, "", ""]
    }

    fn state(&mut self) -> (&mut bool, &mut u8, Option<&mut u32>) {
        (&mut self.starred, &mut self.rating, None)
    }
}

/// The records of one kind, each as the text it is kept as, and their index.
struct Part {
    rows: Vec<Box<RawValue>>,
    index: Index,
}

impl Part {
    /// None: a row does not read as a `T`.
    fn new<T: Listed>(rows: Vec<Box<RawValue>>) -> Option<Part> {
        let mut unread = false;
        let index = Index::new(rows.iter().map(|row| {
            let Ok(record) = serde_json::from_str::<T>(row.get()) else {
                unread = true;
                return Default::default();
            };
            record.fields().map(str::to_string)
        }));

        (!unread).then_some(Part { rows, index })
    }

    fn find<T: Listed>(&self, query: &Query, most: usize) -> Vec<T> {
        let hits = self.index.search(query, most);
        let records = hits
            .into_iter()
            .filter_map(|(_, place)| serde_json::from_str(self.rows[place].get()).ok());

        records.collect()
    }
}

struct List {
    fetched_s: u64,
    /// The server's number of songs when the list was fetched; none while it scanned.
    song_count: Option<u64>,
    songs: Part,
    albums: Part,
    artists: Part,
}

/// The list as the file holds it.
#[derive(Serialize, Deserialize)]
struct File<R> {
    /// Whose names these are, not told in clear.
    owner: u64,
    fetched_s: u64,
    song_count: Option<u64>,
    songs: R,
    albums: R,
    artists: R,
}

/// What was heard of a record after the list was fetched.
#[derive(Default, Clone, Copy)]
struct Heard {
    starred: Option<bool>,
    rating: Option<u8>,
    plays: Option<u32>,
    /// The fetch of the list it was heard during or after.
    era: u32,
}

/// Lies over the list until a newer one has it.
#[derive(Default)]
struct Since {
    /// Counts the fetches of the list.
    era: u32,
    heard: HashMap<(Markable, String), Heard>,
}

#[derive(Default)]
struct State {
    /// The file was looked at.
    read: bool,
    list: Option<Arc<List>>,
}

pub(crate) struct Names {
    file: PathBuf,
    /// Server and user; none: there is nothing to keep names of.
    owner: Option<u64>,
    state: Mutex<State>,
    /// Its own lock: the core's thread notes here and must not wait while a list is read.
    since: Mutex<Since>,
    /// Dropped with the list: the thread that renews it ends.
    alive: Mutex<Option<Sender<()>>>,
}

impl Names {
    /// `owner` says whose names these are (server and user).
    pub(crate) fn new(cache: &Path, owner: Option<String>) -> Names {
        Names {
            file: kept::file(cache, "names", VERSION, ["yaml", "yaml"]),
            owner: owner.map(|owner| hash(&owner)),
            state: Mutex::default(),
            since: Mutex::default(),
            alive: Mutex::default(),
        }
    }

    /// The state, the file read first if it was not: who asks meanwhile waits for it.
    fn state(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if !state.read {
            state.read = true;
            state.list = self.owner.and_then(|owner| read(&self.file, owner));
        }

        state
    }

    fn since(&self) -> MutexGuard<'_, Since> {
        self.since.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The kept file is of no use: the next fetch writes it anew.
    #[cfg(feature = "demo")]
    pub(crate) fn forget(&self) {
        let _ = std::fs::remove_file(&self.file);
    }

    /// What of the list fits `text`, up to `most` of each; none without a list.
    pub(crate) fn find(&self, text: &str, most: usize) -> Option<Hits> {
        let list = self.state().list.clone()?;
        let Some(query) = Query::new(text) else {
            return Some(Hits::default());
        };
        let mut hits = Hits {
            songs: list.songs.find(&query, most),
            albums: list.albums.find(&query, most),
            artists: list.artists.find(&query, most),
        };
        let since = self.since();
        lay_over(&since.heard, &mut hits.songs);
        lay_over(&since.heard, &mut hits.albums);
        lay_over(&since.heard, &mut hits.artists);

        Some(hits)
    }

    /// The server just said this of these: newer than the list.
    pub(crate) fn saw_songs(&self, songs: &[Song]) {
        self.saw(songs);
    }

    pub(crate) fn saw_albums(&self, albums: &[Album]) {
        self.saw(albums);
    }

    pub(crate) fn saw_artists(&self, artists: &[Artist]) {
        self.saw(artists);
    }

    fn saw<T: Listed>(&self, records: &[T]) {
        if self.owner.is_none() {
            return;
        }
        let mut since = self.since();
        let era = since.era;
        for record in records {
            let mut record = record.clone();
            let (starred, rating, plays) = record.state();
            let heard = Heard {
                starred: Some(*starred),
                rating: Some(*rating),
                plays: plays.map(|plays| *plays),
                era,
            };
            since
                .heard
                .insert((T::KIND, record.id().to_string()), heard);
        }
    }

    /// The server took this mark.
    pub(crate) fn marked(&self, what: Markable, id: &str, mark: Mark) {
        let mut since = self.since();
        let era = since.era;
        let heard = since.heard.entry((what, id.to_string())).or_default();
        heard.era = era;
        match mark {
            Mark::Starred => heard.starred = Some(true),
            Mark::Unstarred => heard.starred = Some(false),
            Mark::Rated(stars) => heard.rating = Some(stars),
        }
    }

    /// Keeps the list up to date from a thread of its own, the first fetch after `wait`,
    /// until this is dropped.
    pub(crate) fn keep(names: &Arc<Names>, source: Arc<dyn Source>, wait: Duration) {
        if names.owner.is_none() {
            return;
        }
        let mut alive = names.alive.lock().unwrap_or_else(PoisonError::into_inner);
        if alive.is_some() {
            return;
        }
        let (sender, ended) = channel();
        *alive = Some(sender);

        let names = Arc::downgrade(names);
        let spawned = std::thread::Builder::new()
            .name("klang-names".into())
            .spawn(move || renewing(&names, source.as_ref(), &ended, wait));
        if let Err(why) = spawned {
            log::warn!("names not kept: {why}");
        }
    }

    /// Fetches the list anew if it is due; given up once `wanted` says no.
    pub(crate) fn renew(&self, source: &dyn Source, wanted: &dyn Fn() -> bool) {
        let Some(owner) = self.owner else {
            return;
        };
        // No number: the age alone counts. A list fetched while the server scanned has
        // none, so it is fetched once more after the scan.
        let song_count = source.song_count().unwrap_or_default();
        let due = self.state().list.as_ref().is_none_or(|list| {
            let age = now_s().saturating_sub(list.fetched_s);
            age >= KEEP_FOR.as_secs() || (song_count.is_some() && song_count != list.song_count)
        });
        if !due {
            return;
        }

        // What is heard from here on is newer than what comes.
        let era = {
            let mut since = self.since();
            since.era += 1;
            since.era
        };
        match fetch(source, song_count, wanted) {
            Ok(file) => {
                self.adopt(file, owner);
                self.since().heard.retain(|_, heard| heard.era >= era);
            }
            Err(why) => log::warn!("names not renewed: {why}"),
        }
    }

    /// The fetched list counts from now on, and is written.
    fn adopt(&self, mut file: File<Vec<Box<RawValue>>>, owner: u64) {
        file.owner = owner;
        match serde_json::to_string(&file) {
            Ok(text) if text.len() as u64 <= MOST_BYTES => {
                if let Err(why) = put(&self.file, &text) {
                    log::warn!("names not written: {why}");
                }
            }
            Ok(_) => log::warn!("names not written: too many"),
            Err(why) => log::warn!("names not written: {why}"),
        }

        let Some(list) = list(file) else {
            return;
        };
        self.state().list = Some(Arc::new(list));
    }
}

/// Every page, one after the other.
fn fetch(
    source: &dyn Source,
    song_count: Option<u64>,
    wanted: &dyn Fn() -> bool,
) -> Result<File<Vec<Box<RawValue>>>, String> {
    let mut songs = Gathered::default();
    let mut albums = Gathered::default();
    let mut artists = Gathered::default();
    loop {
        if !wanted() {
            return Err("no longer wanted".into());
        }
        let at = [songs.asked, albums.asked, artists.asked];
        let page = source.listing(PAGE, at).map_err(|why| why.to_string())?;
        let new = songs.take(page.songs) + albums.take(page.albums) + artists.take(page.artists);
        // Nothing new: the end, or a server that knows no offset.
        if new == 0 {
            break;
        }
    }

    Ok(File {
        owner: 0,
        fetched_s: now_s(),
        song_count,
        songs: songs.rows,
        albums: albums.rows,
        artists: artists.rows,
    })
}

/// The records of one kind as they come in, each once.
#[derive(Default)]
struct Gathered {
    rows: Vec<Box<RawValue>>,
    ids: HashSet<String>,
    /// Records the server sent so far: the next page begins there.
    asked: usize,
}

impl Gathered {
    /// How many of them were new.
    fn take<T: Listed>(&mut self, records: Vec<T>) -> usize {
        self.asked += records.len();
        let before = self.rows.len();
        for record in records {
            if self.rows.len() >= MOST || !self.ids.insert(record.id().to_string()) {
                continue;
            }
            self.rows.extend(row(&record));
        }

        self.rows.len() - before
    }
}

/// A record as it is kept: without what says nothing, to save room.
fn row<T: Serialize>(record: &T) -> Option<Box<RawValue>> {
    let mut value = serde_json::to_value(record).ok()?;
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, field| match field {
            Value::Null => false,
            Value::Bool(set) => *set,
            Value::String(text) => !text.is_empty(),
            Value::Array(entries) => !entries.is_empty(),
            _ => true,
        });
    }

    serde_json::value::to_raw_value(&value).ok()
}

fn list(file: File<Vec<Box<RawValue>>>) -> Option<List> {
    Some(List {
        fetched_s: file.fetched_s,
        song_count: file.song_count,
        songs: Part::new::<Song>(file.songs)?,
        albums: Part::new::<Album>(file.albums)?,
        artists: Part::new::<Artist>(file.artists)?,
    })
}

/// The kept list, if it is `owner`'s. A file too large or damaged is removed.
fn read(file: &Path, owner: u64) -> Option<Arc<List>> {
    let opened = std::fs::File::open(file).ok()?;
    let small = opened.metadata().is_ok_and(|meta| meta.len() <= MOST_BYTES);
    let mut text = String::new();
    // It may grow while it is read.
    let whole = small && opened.take(MOST_BYTES).read_to_string(&mut text).is_ok();
    let parsed = whole
        .then(|| serde_json::from_str::<File<Vec<Box<RawValue>>>>(&text).ok())
        .flatten();
    // Another server's or user's: not damaged, but not to be shown.
    if parsed.as_ref().is_some_and(|parsed| parsed.owner != owner) {
        return None;
    }
    let list = parsed.and_then(list);
    if list.is_none() {
        log::warn!("kept names are damaged or too large: fetched anew");
        let _ = std::fs::remove_file(file);
    }

    list.map(Arc::new)
}

fn renewing(names: &Weak<Names>, source: &dyn Source, ended: &Receiver<()>, wait: Duration) {
    // The kept list at once, whatever the server does.
    if let Some(names) = names.upgrade() {
        drop(names.state());
    }
    let mut pause = wait;
    // Nothing is ever sent: the channel closes with the list.
    while ended.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
        let Some(names) = names.upgrade() else {
            return;
        };
        // Only this thread still holds the list: its library is gone, the fetch is over.
        names.renew(source, &|| Arc::strong_count(&names) > 1);
        pause = CHECK_EVERY;
    }
}

fn lay_over<T: Listed>(heard: &HashMap<(Markable, String), Heard>, records: &mut [T]) {
    for record in records {
        let Some(heard) = heard.get(&(T::KIND, record.id().to_string())).copied() else {
            continue;
        };
        let (starred, rating, plays) = record.state();
        *starred = heard.starred.unwrap_or(*starred);
        *rating = heard.rating.unwrap_or(*rating);
        if let Some(plays) = plays {
            *plays = heard.plays.unwrap_or(*plays);
        }
    }
}

/// The own hits for `text` and what the server found, best first, up to `most` of each and
/// none twice. Where both have one, the server's is newer.
pub(crate) fn merge(text: &str, own: Hits, server: Hits, most: usize) -> Hits {
    let query = Query::new(text);
    let query = query.as_ref();
    Hits {
        songs: merged(query, own.songs, server.songs, most),
        albums: merged(query, own.albums, server.albums, most),
        artists: merged(query, own.artists, server.artists, most),
    }
}

fn merged<T: Listed>(query: Option<&Query>, own: Vec<T>, server: Vec<T>, most: usize) -> Vec<T> {
    let mut all = server;
    let known: HashSet<String> = all.iter().map(|one| one.id().to_string()).collect();
    all.extend(own.into_iter().filter(|one| !known.contains(one.id())));
    let Some(query) = query else {
        all.truncate(most);
        return all;
    };

    let index = Index::new(all.iter().map(Listed::fields));
    let ranked = index.search(query, all.len());
    let mut order: Vec<usize> = ranked.into_iter().map(|(_, place)| place).collect();
    // What the server found by something else than a name stands last, in its order.
    let fitting: HashSet<usize> = order.iter().copied().collect();
    order.extend((0..all.len()).filter(|place| !fitting.contains(place)));

    let mut all: Vec<Option<T>> = all.into_iter().map(Some).collect();
    let best = order.into_iter().take(most);
    best.filter_map(|place| all[place].take()).collect()
}

/// Stable enough: another one after an update of Rust only costs one fetch.
fn hash(owner: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    owner.hash(&mut hasher);
    hasher.finish()
}

fn now_s() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map(|since| since.as_secs()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
