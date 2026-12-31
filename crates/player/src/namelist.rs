//! The names of every song, album and artist of one server and user, kept so that klang
//! searches itself (`find.rs`): in the background from the server, on disk for the next
//! start.
//!
//! ```text
//!  server ──pages, one after the other──▶ List ──▶ cache `names-1.yaml`
//!                                          │ ◀───── next start
//!  typed ──▶ find ──▶ own hits ──┐         │
//!  server ──search──▶ its hits ──┴▶ merge ──▶ Hits
//!  server ──every heart, once an hour──┐
//!  what the library hears later ───────┴▶ lies over the list (hearts, stars, plays)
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
use serde_json::value::RawValue;

use crate::find::{FIELDS, Index, Query};
use crate::kept;
use crate::settings::put;
use crate::source::{NoNames, Source};

mod fetch;

use fetch::fetch;
#[cfg(test)]
use fetch::{Gathered, row};

/// Of the kept list. It goes up when a record means something else.
const VERSION: u32 = 1;
/// A list this old is fetched anew, also where the server tells of no scan.
const KEEP_FOR: Duration = Duration::from_secs(24 * 60 * 60);
/// How often it is looked whether the list is due.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// After a fetch that failed: a server restarting is back by then. Doubled with every
/// further failure, up to `CHECK_EVERY`.
const RETRY_SOON: Duration = Duration::from_secs(5 * 60);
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
    /// Where each record lies, by its id.
    places: HashMap<String, usize>,
}

impl Part {
    /// None: a row does not read as a `T`.
    fn new<T: Listed>(rows: Vec<Box<RawValue>>) -> Option<Part> {
        let mut unread = false;
        let mut places = HashMap::new();
        let index = Index::new(rows.iter().enumerate().map(|(place, row)| {
            let Ok(record) = serde_json::from_str::<T>(row.get()) else {
                unread = true;
                return Default::default();
            };
            places.insert(record.id().to_string(), place);
            record.fields().map(str::to_string)
        }));

        (!unread).then_some(Part {
            rows,
            index,
            places,
        })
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
#[serde(rename_all = "kebab-case")]
struct File<R> {
    /// Whose names these are, not told in clear.
    owner: u64,
    fetched_s: u64,
    song_count: Option<u64>,
    songs: R,
    albums: R,
    artists: R,
}

/// A value and the fetch it was heard during or after.
type Dated<T> = Option<(T, u32)>;

/// What was heard of a record after the list was fetched.
#[derive(Default, Clone, Copy)]
struct Heard {
    starred: Dated<bool>,
    rating: Dated<u8>,
    plays: Dated<u32>,
}

impl Heard {
    /// Without what was heard before the fetch `era`.
    fn since(self, era: u32) -> Heard {
        Heard {
            starred: self.starred.filter(|(_, heard)| *heard >= era),
            rating: self.rating.filter(|(_, heard)| *heard >= era),
            plays: self.plays.filter(|(_, heard)| *heard >= era),
        }
    }
}

/// Lies over the list until a newer one has it.
#[derive(Default)]
struct Since {
    /// Counts the fetches of the list.
    era: u32,
    heard: HashMap<(Markable, String), Heard>,
    /// Everything with a heart, as the server last listed it.
    stars: Option<HashSet<(Markable, String)>>,
}

/// How a look for news ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Renewed {
    Done,
    /// The list was due and did not come.
    Failed,
    /// The sign-in was refused: nothing more was asked.
    Refused,
}

impl Renewed {
    /// How long until the next look; `soon` is that after a failure, longer each time.
    fn pause(self, soon: &mut Duration) -> Duration {
        match self {
            Renewed::Done => {
                *soon = RETRY_SOON;
                CHECK_EVERY
            }
            Renewed::Failed => {
                let pause = *soon;
                *soon = (pause * 2).min(CHECK_EVERY);
                pause
            }
            Renewed::Refused => {
                log::warn!("names not renewed: the server refused the sign-in");
                CHECK_EVERY
            }
        }
    }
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
        lay_over(&since, &mut hits.songs);
        lay_over(&since, &mut hits.albums);
        lay_over(&since, &mut hits.artists);

        Some(hits)
    }

    /// The songs of `ids` the list holds, by id; none without a list.
    pub(crate) fn songs(&self, ids: &[&str]) -> HashMap<String, Song> {
        let Some(list) = self.state().list.clone() else {
            return HashMap::new();
        };
        let mut songs: Vec<Song> = ids
            .iter()
            .filter_map(|id| list.songs.places.get(*id))
            .filter_map(|place| serde_json::from_str(list.songs.rows[*place].get()).ok())
            .collect();
        lay_over(&self.since(), &mut songs);

        songs
            .into_iter()
            .map(|song| (song.id.clone(), song))
            .collect()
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
                starred: Some((*starred, era)),
                rating: Some((*rating, era)),
                plays: plays.map(|plays| (*plays, era)),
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
        match mark {
            Mark::Starred => heard.starred = Some((true, era)),
            Mark::Unstarred => heard.starred = Some((false, era)),
            Mark::Rated(stars) => heard.rating = Some((stars, era)),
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

    /// Fetches the list anew if it is due, and the hearts; given up once `wanted` says no.
    pub(crate) fn renew(&self, source: &dyn Source, wanted: &dyn Fn() -> bool) -> Renewed {
        let Some(owner) = self.owner else {
            return Renewed::Done;
        };
        let renewed = self.renew_list(owner, source, wanted);
        let ask_stars = renewed != Renewed::Refused && wanted() && self.state().list.is_some();
        if !ask_stars {
            return renewed;
        }

        match self.renew_stars(source) {
            Renewed::Refused => Renewed::Refused,
            _ => renewed,
        }
    }

    fn renew_list(&self, owner: u64, source: &dyn Source, wanted: &dyn Fn() -> bool) -> Renewed {
        // No number: the age alone counts. A list fetched while the server scanned has
        // none, so it is fetched once more after the scan.
        let song_count = match source.song_count() {
            Ok(count) => count,
            Err(NoNames::Refused) => return Renewed::Refused,
            Err(NoNames::Failed(_)) => None,
        };
        let due = self.state().list.as_ref().is_none_or(|list| {
            let age = now_s().saturating_sub(list.fetched_s);
            age >= KEEP_FOR.as_secs() || (song_count.is_some() && song_count != list.song_count)
        });
        if !due {
            return Renewed::Done;
        }

        // What is heard from here on is newer than what comes.
        let era = self.new_era();
        match fetch(source, song_count, wanted) {
            Ok(file) => {
                self.adopt(file, owner);
                let mut since = self.since();
                for heard in since.heard.values_mut() {
                    *heard = heard.since(era);
                }
                since.stars = None;
                Renewed::Done
            }
            Err(NoNames::Refused) => Renewed::Refused,
            Err(NoNames::Failed(why)) if wanted() => {
                log::warn!("names not renewed: {why}");
                Renewed::Failed
            }
            Err(_) => Renewed::Done,
        }
    }

    /// One request: hearts given or taken elsewhere, without fetching the list.
    fn renew_stars(&self, source: &dyn Source) -> Renewed {
        let era = self.new_era();
        let hits = match source.stars() {
            Ok(Some(hits)) => hits,
            Ok(None) => return Renewed::Done,
            Err(NoNames::Refused) => return Renewed::Refused,
            Err(NoNames::Failed(why)) => {
                log::debug!("hearts not renewed: {why}");
                return Renewed::Done;
            }
        };
        let mut stars = HashSet::new();
        stars.extend(keys(&hits.songs));
        stars.extend(keys(&hits.albums));
        stars.extend(keys(&hits.artists));

        let mut since = self.since();
        // Hearts heard before the request are older than its answer, those since newer.
        for heard in since.heard.values_mut() {
            heard.starred = heard.since(era).starred;
        }
        since.stars = Some(stars);

        Renewed::Done
    }

    fn new_era(&self) -> u32 {
        let mut since = self.since();
        since.era += 1;
        since.era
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
    let mut soon = RETRY_SOON;
    // Nothing is ever sent: the channel closes with the list.
    while ended.recv_timeout(pause) == Err(RecvTimeoutError::Timeout) {
        let Some(names) = names.upgrade() else {
            return;
        };
        // Only this thread still holds the list: its library is gone, the fetch is over.
        pause = names
            .renew(source, &|| Arc::strong_count(&names) > 1)
            .pause(&mut soon);
    }
}

fn keys<T: Listed>(records: &[T]) -> impl Iterator<Item = (Markable, String)> + '_ {
    records
        .iter()
        .map(|record| (T::KIND, record.id().to_string()))
}

fn lay_over<T: Listed>(since: &Since, records: &mut [T]) {
    if since.stars.is_none() && since.heard.is_empty() {
        return;
    }
    for record in records {
        let key = (T::KIND, record.id().to_string());
        let heard = since.heard.get(&key).copied().unwrap_or_default();
        let listed = since.stars.as_ref().map(|stars| stars.contains(&key));
        let (starred, rating, plays) = record.state();
        let kept = heard.starred.map(|(starred, _)| starred).or(listed);
        *starred = kept.unwrap_or(*starred);
        *rating = heard.rating.map_or(*rating, |(rating, _)| rating);
        if let Some(plays) = plays {
            *plays = heard.plays.map_or(*plays, |(heard, _)| heard);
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
    let server_count = server.len();
    let mut all = server;
    let known: HashSet<String> = all.iter().map(|one| one.id().to_string()).collect();
    all.extend(own.into_iter().filter(|one| !known.contains(one.id())));
    let Some(query) = query else {
        all.truncate(most);
        return all;
    };

    // Names that fit as typed; then what else the server found, by lyrics say, in its
    // order; the own guesses at a typo last.
    let index = Index::new(all.iter().map(Listed::fields));
    let ranked = index.search(query, all.len());
    let (guessed, fitting): (Vec<_>, Vec<_>) =
        ranked.into_iter().partition(|(score, _)| score.guessed());
    let mut order: Vec<usize> = fitting.into_iter().map(|(_, place)| place).collect();
    let fitted: HashSet<usize> = order.iter().copied().collect();
    order.extend((0..server_count).filter(|place| !fitted.contains(place)));
    order.extend(
        guessed
            .into_iter()
            .map(|(_, place)| place)
            .filter(|place| *place >= server_count),
    );

    let mut all: Vec<Option<T>> = all.into_iter().map(Some).collect();
    let best = order.into_iter().take(most);
    best.filter_map(|place| all[place].take()).collect()
}

/// FNV-1a: the same in every version of klang and Rust, as the file must read on.
fn hash(owner: &str) -> u64 {
    const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    owner.bytes().fold(BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    })
}

fn now_s() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map(|since| since.as_secs()).unwrap_or_default()
}

/// What the kept file holds, for the test of its format.
#[cfg(test)]
#[derive(Debug, PartialEq)]
pub(crate) struct Kept {
    pub(crate) fetched_s: u64,
    pub(crate) song_count: Option<u64>,
    pub(crate) songs: Vec<Song>,
    pub(crate) albums: Vec<Album>,
    pub(crate) artists: Vec<Artist>,
}

#[cfg(test)]
impl Names {
    /// Writes `kept` as a fetch would.
    pub(crate) fn write(&self, kept: &Kept) {
        let rows = File {
            owner: 0,
            fetched_s: kept.fetched_s,
            song_count: kept.song_count,
            songs: kept.songs.iter().filter_map(row).collect(),
            albums: kept.albums.iter().filter_map(row).collect(),
            artists: kept.artists.iter().filter_map(row).collect(),
        };
        self.adopt(rows, self.owner.expect("an owner"));
    }

    /// What the file says, as it is read at a start.
    pub(crate) fn read_back(&self) -> Option<Kept> {
        let list = self.state().list.clone()?;
        let records = |part: &Part| {
            part.rows
                .iter()
                .map(|row| row.get())
                .collect::<Vec<_>>()
                .join(",")
        };
        Some(Kept {
            fetched_s: list.fetched_s,
            song_count: list.song_count,
            songs: serde_json::from_str(&format!("[{}]", records(&list.songs))).ok()?,
            albums: serde_json::from_str(&format!("[{}]", records(&list.albums))).ok()?,
            artists: serde_json::from_str(&format!("[{}]", records(&list.artists))).ok()?,
        })
    }
}

#[cfg(test)]
mod tests;
