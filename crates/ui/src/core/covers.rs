//! Album covers for the pages: `ask` answers at once (a `file://` URL if the picture was
//! loaded in this session, else "") and starts a load that reports once, how it ended.
//!
//! ```text
//!  service thread                      COVER_THREADS workers
//!  ask(id, size) ── jobs (channel) ──▶ Library::cover  (blocking, cached on disk)
//!  poll() ◀──────── Arrived::Cover ─── url, or why not
//! ```
//!
//! The service's thread only touches its own maps: never a lock, a file download or the network.
//! A failed cover is logged and not asked of the server again until `reset` (a new connect)
//! or `retry_failed` (a window left). `reset` also leaves the loads of the server before
//! behind: what was still open is asked of the new one, by new workers, and what the old ones
//! still bring is dropped.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use klang_player::Library;

use super::{Arrived, Update};

/// Downloads at once; a page asking for hundreds of covers queues the rest.
const COVER_THREADS: usize = 4;

/// A picture and its size in pixels: one load, one file.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) struct Key {
    id: String,
    size: u32,
}

/// From one `start` to the next; a load holds it weakly and is stale once it is gone.
type Round = Weak<()>;

struct Job {
    library: Library,
    key: Key,
    round: Round,
}

/// How a load ended.
pub(super) struct Done {
    key: Key,
    round: Round,
    path: Result<PathBuf, String>,
}

pub(super) struct Covers {
    results: Sender<Arrived>,
    round: Arc<()>,
    /// Set once the player is open and Navidrome answered.
    library: Option<Library>,
    /// Why no library will come: asks fail at once.
    gone: Option<String>,
    /// Loaded in this session: the file and its URL.
    done: HashMap<Key, (PathBuf, String)>,
    /// Asked, no result yet (queued, running or waiting for the library).
    started: HashSet<Key>,
    failed: HashSet<Key>,
    /// Asked before the library was there.
    waiting: Vec<Key>,
    /// Starts with the first job.
    jobs: Option<Sender<Job>>,
    /// Reports made outside `arrived`, handed out by the next poll.
    out: Vec<Update>,
}

impl Covers {
    pub(super) fn new(results: Sender<Arrived>) -> Covers {
        Covers {
            results,
            round: Arc::default(),
            library: None,
            gone: None,
            done: HashMap::new(),
            started: HashSet::new(),
            failed: HashSet::new(),
            waiting: Vec::new(),
            jobs: None,
            out: Vec::new(),
        }
    }

    /// The URL of the picture if this session loaded it; else "" and a load starts (unless
    /// one runs or it failed), which reports once. No id or no size is no picture.
    pub(super) fn ask(&mut self, id: &str, size: i32) -> String {
        let size = match u32::try_from(size) {
            Ok(size) if size > 0 && !id.is_empty() => size,
            _ => return String::new(),
        };

        let key = Key {
            id: id.to_string(),
            size,
        };
        if let Some((path, url)) = self.done.get(&key) {
            if path.exists() {
                return url.clone();
            }
            // Trimmed from the cache since: load it again.
            self.done.remove(&key);
        }
        if self.started.contains(&key) || self.failed.contains(&key) {
            return String::new();
        }

        self.started.insert(key.clone());
        match (&self.library, self.gone.clone()) {
            (Some(library), _) => self.dispatch(library.clone(), key),
            (None, Some(why)) => self.fail(key, &why),
            (None, None) => self.waiting.push(key),
        }

        String::new()
    }

    /// The library is there: what waited loads now.
    pub(super) fn open(&mut self, library: Library) {
        self.library = Some(library.clone());
        for key in std::mem::take(&mut self.waiting) {
            self.dispatch(library.clone(), key);
        }
    }

    /// No library will come, for `why`: what waited fails, and so does every ask.
    pub(super) fn give_up(&mut self, why: &str) {
        self.gone = Some(why.to_string());
        for key in std::mem::take(&mut self.waiting) {
            self.fail(key, why);
        }
    }

    /// What failed may be asked for again.
    pub(super) fn retry_failed(&mut self) {
        self.failed.clear();
    }

    /// A new start: the library may change, failed covers may be asked again. What is still
    /// loading from the old one waits for the new one.
    pub(super) fn reset(&mut self) {
        self.round = Arc::default();
        self.jobs = None;
        self.waiting = self.started.iter().cloned().collect();
        self.library = None;
        self.gone = None;
        self.failed.clear();
    }

    pub(super) fn take_updates(&mut self) -> Vec<Update> {
        std::mem::take(&mut self.out)
    }

    /// A worker is done; None if it worked for an earlier start.
    pub(super) fn arrived(&mut self, done: Done) -> Option<Update> {
        let Done { key, round, path } = done;
        if stale(&round) {
            return None;
        }
        self.started.remove(&key);
        let path = match path {
            Ok(path) => path,
            Err(why) => {
                self.failed.insert(key.clone());
                log::warn!("cover {} at {} px: {why}", key.id, key.size);
                return Some(report(&key, String::new()));
            }
        };

        let url = file_url(&path);
        self.done.insert(key.clone(), (path, url.clone()));
        Some(report(&key, url))
    }

    fn dispatch(&mut self, library: Library, key: Key) {
        let results = &self.results;
        let jobs = self.jobs.get_or_insert_with(|| pool(results));
        let job = Job {
            library,
            key,
            round: Arc::downgrade(&self.round),
        };
        if let Err(lost) = jobs.send(job) {
            self.fail(lost.0.key, "no worker");
        }
    }

    /// Ends a started load that never ran.
    fn fail(&mut self, key: Key, why: &str) {
        log::warn!("cover {} at {} px: {why}", key.id, key.size);
        self.started.remove(&key);
        self.out.push(report(&key, String::new()));
        self.failed.insert(key);
    }
}

fn stale(round: &Round) -> bool {
    round.strong_count() == 0
}

fn report(key: &Key, url: String) -> Update {
    Update::Cover {
        id: key.id.clone(),
        size: key.size,
        url,
    }
}

/// The workers; they end when the returned sender is dropped.
fn pool(results: &Sender<Arrived>) -> Sender<Job> {
    let (jobs, queue) = channel();
    let queue = Arc::new(Mutex::new(queue));
    for _ in 0..COVER_THREADS {
        let (queue, results) = (queue.clone(), results.clone());
        std::thread::spawn(move || work(&queue, &results));
    }

    jobs
}

fn work(queue: &Mutex<Receiver<Job>>, results: &Sender<Arrived>) {
    loop {
        // Only workers wait on this lock, and only while idle.
        let job = queue.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok(Job {
            library,
            key,
            round,
        }) = job
        else {
            return;
        };
        if stale(&round) {
            continue;
        }

        let path = library.cover(&key.id, key.size).map_err(|e| e.to_string());
        let done = Done { key, round, path };
        if results.send(Arrived::Cover(done)).is_err() {
            return;
        }
    }
}

/// `file://` and the path, bytes outside letters, digits and `-._~/` as `%XX`.
fn file_url(path: &std::path::Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            url.push(char::from(byte));
            continue;
        }
        url.push_str(&format!("%{byte:02X}"));
    }

    url
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    #[cfg(feature = "demo")]
    use std::time::{Duration, Instant};

    use klang_player::KeyStore;

    use super::*;
    use crate::core::Core;

    #[cfg(feature = "demo")]
    const TIMEOUT: Duration = Duration::from_secs(30);
    /// Long enough for a load that should not have started to report.
    #[cfg(feature = "demo")]
    const QUIET: Duration = Duration::from_millis(100);
    #[cfg(feature = "demo")]
    const ALBUM: &str = "harbour-lights";

    #[test]
    fn a_path_becomes_a_file_url() {
        let url = file_url(Path::new("/home/a b/ä/covers/x%1-300.cover"));
        assert_eq!(url, "file:///home/a%20b/%C3%A4/covers/x%251-300.cover");
    }

    fn covers_in(updates: &[Update]) -> Vec<(String, u32, String)> {
        updates
            .iter()
            .filter_map(|update| match update {
                Update::Cover { id, size, url } => Some((id.clone(), *size, url.clone())),
                _ => None,
            })
            .collect()
    }

    #[cfg(feature = "demo")]
    /// Polls until `count` covers reported (or the time is up); everything that came.
    fn poll_covers(core: &mut Core, count: usize) -> Vec<(String, u32, String)> {
        let start = Instant::now();
        let mut found = Vec::new();
        while found.len() < count && start.elapsed() < TIMEOUT {
            found.extend(covers_in(&core.poll()));
            std::thread::sleep(Duration::from_millis(10));
        }

        found
    }

    fn core(name: &str) -> (Core, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("klang-covers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);

        (core, dir)
    }

    /// A core with the demo library.
    #[cfg(feature = "demo")]
    fn demo_core(name: &str) -> (Core, std::path::PathBuf) {
        let (mut core, dir) = core(name);
        core.origin = crate::core::Origin::Demo;

        (core, dir)
    }

    /// Asked before the player is open it waits; once open it loads, reports once, and
    /// the next ask is answered at once.
    #[cfg(feature = "demo")]
    #[test]
    fn a_cover_waits_for_the_player_and_reports_once() {
        let (mut core, dir) = demo_core("waits");
        assert_eq!(core.cover(ALBUM, 64), "");
        assert!(covers_in(&core.poll()).is_empty());

        core.connect();
        let found = poll_covers(&mut core, 1);
        let again = core.cover(ALBUM, 64);
        std::thread::sleep(QUIET);
        let later = covers_in(&core.poll());
        let _ = std::fs::remove_dir_all(dir);

        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.as_str(), found[0].1), (ALBUM, 64));
        assert!(found[0].2.starts_with("file:///"), "{}", found[0].2);
        assert_eq!(again, found[0].2);
        assert!(later.is_empty(), "reported twice: {later:?}");
    }

    /// Hundreds of asks at once all report, each once, and asking again while they run
    /// starts nothing.
    #[cfg(feature = "demo")]
    #[test]
    fn hundreds_of_covers_all_report_once() {
        const COUNT: i32 = 300;
        let (mut core, dir) = demo_core("many");
        core.connect();
        for size in 1..=COUNT {
            assert_eq!(core.cover(ALBUM, size), "");
        }
        for size in 1..=COUNT {
            core.cover(ALBUM, size);
        }
        let found = poll_covers(&mut core, COUNT as usize);
        std::thread::sleep(QUIET);
        let extra = covers_in(&core.poll());
        let _ = std::fs::remove_dir_all(dir);

        let mut sizes: Vec<i32> = found.iter().map(|cover| cover.1 as i32).collect();
        sizes.sort();
        assert_eq!(sizes, (1..=COUNT).collect::<Vec<_>>());
        assert!(found.iter().all(|cover| !cover.2.is_empty()));
        assert!(extra.is_empty());
    }

    /// A cover that fails reports "" once, is no trouble, is not asked again, and is after
    /// a new start.
    #[cfg(feature = "demo")]
    #[test]
    fn a_failed_cover_is_quiet_and_not_asked_in_a_loop() {
        let (mut core, dir) = demo_core("failed");
        core.connect();
        core.cover("no-such-album", 64);
        let mut updates = Vec::new();
        let start = Instant::now();
        while covers_in(&updates).is_empty() && start.elapsed() < TIMEOUT {
            updates.extend(core.poll());
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            covers_in(&updates),
            [("no-such-album".to_string(), 64, String::new())]
        );
        assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));

        assert_eq!(core.cover("no-such-album", 64), "");
        std::thread::sleep(QUIET);
        assert!(covers_in(&core.poll()).is_empty(), "asked again in a loop");

        core.connect();
        core.cover("no-such-album", 64);
        let retried = poll_covers(&mut core, 1);
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(retried.len(), 1);
    }

    /// A test's player over the servers keeps its cache in the test's folder.
    #[test]
    fn the_servers_player_caches_in_the_tests_folder() {
        let (mut core, dir) = core("folders");
        core.open(klang_player::Muse::Skip).unwrap();
        let made = ["audio", "covers", "waves", "beats"]
            .iter()
            .map(|name| dir.join("cache").join(name).is_dir())
            .collect::<Vec<_>>();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(made, [true; 4]);
    }

    /// A server that takes connections and never answers, then a new start on one that does:
    /// what was asked of the first comes from the second, at once and only once.
    #[cfg(feature = "demo")]
    #[test]
    fn a_new_start_leaves_a_hanging_server_behind() {
        const COUNT: i32 = 8;
        const SOON: Duration = Duration::from_secs(10);
        let hangs = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (mut core, dir) = core("hangs");
        let mut settings = core.settings.get();
        settings.navidrome.url = format!("http://{}", hangs.local_addr().unwrap());
        core.settings.set(settings);
        core.open(klang_player::Muse::Skip).unwrap();
        core.run_waiting();
        for size in 1..=COUNT {
            core.cover(ALBUM, size);
        }

        core.origin = crate::core::Origin::Demo;
        core.connect();
        core.cover(ALBUM, 1);
        let start = Instant::now();
        let found = poll_covers(&mut core, COUNT as usize);
        let took = start.elapsed();
        let _ = std::fs::remove_dir_all(dir);

        assert!(took < SOON, "only after {took:?}: {found:?}");
        assert!(found.iter().all(|cover| !cover.2.is_empty()), "{found:?}");
    }

    /// A failure from before a new start, picked up after it, does not bar the cover.
    #[cfg(feature = "demo")]
    #[test]
    fn a_late_failure_of_an_earlier_start_is_ignored() {
        let (mut core, dir) = demo_core("late");
        core.connect();
        core.cover("no-such-album", 64);
        let late = core.loads.1.recv_timeout(TIMEOUT).unwrap();

        core.connect();
        let found = covers_in(&core.take(late));
        let _ = std::fs::remove_dir_all(dir);
        assert!(found.is_empty(), "{found:?}");
    }

    /// Before its layout a page has no width yet: that is no size to load.
    #[test]
    fn no_size_is_no_load() {
        let (mut core, dir) = core("width");
        core.covers.give_up("no player");
        core.cover("a", 0);
        core.cover("a", -1);
        let found = covers_in(&core.poll());
        let _ = std::fs::remove_dir_all(dir);
        assert!(found.is_empty(), "{found:?}");
    }

    /// With no player to come, a cover fails at once instead of waiting for ever.
    #[test]
    fn a_cover_fails_when_the_player_never_opens() {
        let (mut core, dir) = core("never");
        core.cover("a", 64);
        core.covers.give_up("no player");
        core.cover("b", 64);
        let found = covers_in(&core.poll());
        let _ = std::fs::remove_dir_all(dir);

        let mut ids: Vec<&str> = found.iter().map(|cover| cover.0.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["a", "b"]);
        assert!(found.iter().all(|cover| cover.2.is_empty()));
    }
}
