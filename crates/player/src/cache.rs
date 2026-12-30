//! The downloaded audio files. Every path that wants a song (voices, playing it, the next
//! song) asks here, so a song is downloaded once however many ask at the same time; a file
//! asked for again counts as newest so trimming takes others first; a file that would not play
//! is forgotten and downloaded again next time.
//!
//! While a file is written, an empty marker `<file>.loading` lies beside it: such a file is
//! not complete, trimming leaves it alone, and one found at start (a crash) is deleted.
//!
//! ```text
//!  voices ──┐
//!  play  ───┼──▶ get(song) ── one flight per song ──▶ <dir>/<id>.<suffix>
//!  next  ───┘          a second caller waits, then finds the file
//! ```

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

/// Ending of the marker that says a file is still being written.
const MARKER_SUFFIX: &str = ".loading";

/// Whether `path` is a marker or a file with one.
fn is_loading(path: &Path) -> bool {
    marked_by(path).is_some() || marker_of(path).exists()
}

/// The file `path` is the marker of, if it is one. A marker has two endings
/// (`a.flac.loading`), a song's file only one, so `x.loading` is a song.
fn marked_by(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let file = name.strip_suffix(MARKER_SUFFIX)?;
    file.contains('.').then(|| path.with_file_name(file))
}

/// The marker of `file`, beside it.
fn marker_of(file: &Path) -> PathBuf {
    let mut name = OsString::from(file.as_os_str());
    name.push(MARKER_SUFFIX);
    PathBuf::from(name)
}

#[derive(Clone)]
pub(crate) struct AudioCache {
    dir: PathBuf,
    /// Size the cache is trimmed to after each download.
    bytes: u64,
    /// One lock per song being fetched: a second caller waits on it.
    flights: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
}

impl AudioCache {
    pub(crate) fn new(dir: PathBuf, bytes: u64) -> AudioCache {
        AudioCache::sweep(&dir);
        AudioCache {
            dir,
            bytes,
            flights: Arc::default(),
        }
    }

    /// The whole file `<key>.<suffix>` if it is there, after waiting for a download of it
    /// that runs. Never starts one.
    pub(crate) fn find(&self, key: &str, suffix: &str) -> Option<PathBuf> {
        let path = self.dir.join(format!("{key}.{suffix}"));
        let flight = self.flight(key);
        let whole = {
            let _waits = flight.lock().unwrap_or_else(PoisonError::into_inner);
            path.exists() && !marker_of(&path).exists()
        };
        self.land(key, flight);

        whole.then_some(path)
    }

    /// Like `find`, but never waits: a file still being downloaded is not there yet.
    pub(crate) fn peek(&self, key: &str, suffix: &str) -> Option<PathBuf> {
        let path = self.dir.join(format!("{key}.{suffix}"));
        (path.exists() && !marker_of(&path).exists()).then_some(path)
    }

    /// Deletes what a crash left: files with a marker, and the markers. Not in a relative
    /// folder (no `HOME`): what lies there is not known to be klang's.
    fn sweep(dir: &Path) {
        if !dir.is_absolute() {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(Result::ok) {
            let marker = entry.path();
            let Some(file) = marked_by(&marker) else {
                continue;
            };
            let _ = std::fs::remove_file(file);
            let _ = std::fs::remove_file(&marker);
        }
    }

    /// The local file `<key>.<suffix>`, made by `make` (download, render) if missing.
    /// Blocking; callers for the same key wait for the first one.
    pub(crate) fn get<E>(
        &self,
        key: &str,
        suffix: &str,
        make: impl FnOnce(&Path) -> Result<(), E>,
    ) -> Result<PathBuf, E> {
        let path = self.dir.join(format!("{key}.{suffix}"));
        let flight = self.flight(key);
        let found = self.get_in_flight(&flight, &path, make);
        self.land(key, flight);
        found
    }

    /// `get` while holding the song's flight.
    fn get_in_flight<E>(
        &self,
        flight: &Mutex<()>,
        path: &Path,
        make: impl FnOnce(&Path) -> Result<(), E>,
    ) -> Result<PathBuf, E> {
        let _waits = flight.lock().unwrap_or_else(PoisonError::into_inner);
        let path = path.to_path_buf();
        if path.exists() {
            // In use again: newest, so trimming takes others first.
            let _ = std::fs::File::options()
                .append(true)
                .open(&path)
                .and_then(|file| file.set_modified(SystemTime::now()));
            return Ok(path);
        }
        // The marker lies there while `make` writes: until it is gone the file is not whole.
        let marker = marker_of(&path);
        let _ = std::fs::File::create(&marker);
        let made = make(&path);
        let _ = std::fs::remove_file(&marker);
        if let Err(error) = made {
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
        self.trim(&path);
        Ok(path)
    }

    /// Removes every file of `key`, e.g. one that could not be decoded.
    pub(crate) fn forget(&self, key: &str) {
        let flight = self.flight(key);
        self.forget_in_flight(&flight, key);
        self.land(key, flight);
    }

    /// `forget` while holding the song's flight.
    fn forget_in_flight(&self, flight: &Mutex<()>, key: &str) {
        let _waits = flight.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.dir.is_absolute() {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let prefix = format!("{key}.");
        for entry in entries.filter_map(Result::ok) {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// Drops the oldest files until the cache fits its size again; `keep` stays, and so does
    /// every file still being written (with its marker).
    fn trim(&self, keep: &Path) {
        if !self.dir.is_absolute() {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter(|entry| !is_loading(&entry.path()))
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                Some((meta.modified().ok()?, meta.len(), entry.path()))
            })
            .collect();
        files.sort();

        let mut total: u64 = files.iter().map(|(_, len, _)| len).sum();
        for (_, len, path) in files {
            if total <= self.bytes {
                return;
            }
            if path == keep {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
            }
        }
    }

    /// Drops the song's flight once nobody else holds it, so the map does not grow with
    /// every song of a long session. Our own handle goes while the map is locked, so of
    /// two callers finishing together the second sees it gone and removes the entry.
    fn land(&self, key: &str, flight: Arc<Mutex<()>>) {
        let mut flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
        // One reference in the map, one here: nobody else waits.
        if Arc::strong_count(&flight) == 2 {
            flights.remove(key);
        }
        drop(flight);
    }

    fn flight(&self, key: &str) -> Arc<Mutex<()>> {
        let mut flights = self.flights.lock().unwrap_or_else(PoisonError::into_inner);
        flights.entry(key.to_string()).or_default().clone()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    fn cache(bytes: u64) -> (tempfile::TempDir, AudioCache) {
        let dir = tempfile::tempdir().unwrap();
        let cache = AudioCache::new(dir.path().to_path_buf(), bytes);
        (dir, cache)
    }

    /// A slow download writing `bytes` bytes, counted in `made`.
    fn slow(made: &AtomicUsize, bytes: usize) -> impl FnOnce(&Path) -> Result<(), String> + '_ {
        move |path| {
            made.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(100));
            std::fs::write(path, vec![1u8; bytes]).map_err(|e| e.to_string())
        }
    }

    /// Without `HOME` the folder is relative: what lies there may be anyone's.
    #[test]
    fn nothing_is_removed_in_a_relative_folder() {
        let dir = tempfile::tempdir_in(".").unwrap();
        let near = PathBuf::from(dir.path().file_name().unwrap());
        for name in ["old.flac", "half.flac", "half.flac.loading"] {
            std::fs::write(near.join(name), "bytes").unwrap();
        }

        let cache = AudioCache::new(near.clone(), 1);
        cache.trim(&near.join("new.flac"));
        cache.forget("old");
        assert_eq!(std::fs::read_dir(&near).unwrap().count(), 3);
    }

    #[test]
    fn two_callers_at_once_download_a_song_once() {
        let (_dir, cache) = cache(u64::MAX);
        let made = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| cache.get("a", "flac", slow(&made, 10)).unwrap());
            }
        });
        assert_eq!(made.load(Ordering::SeqCst), 1, "downloaded more than once");
    }

    #[test]
    fn a_file_in_use_is_not_trimmed_first() {
        // "old" was downloaded first but is asked for again: "mid" is the stale one.
        let (dir, cache) = cache(25);
        let made = AtomicUsize::new(0);
        cache.get("old", "flac", slow(&made, 10)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        cache.get("mid", "flac", slow(&made, 10)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        cache.get("old", "flac", slow(&made, 10)).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        cache.get("new", "flac", slow(&made, 10)).unwrap();

        let old = dir.path().join("old.flac").exists();
        let mid = dir.path().join("mid.flac").exists();
        assert!(old && !mid, "old kept: {old}, mid kept: {mid}");
    }

    #[test]
    fn a_forgotten_song_is_downloaded_again() {
        let (_dir, cache) = cache(u64::MAX);
        let made = AtomicUsize::new(0);
        cache.get("a", "flac", slow(&made, 10)).unwrap();
        cache.forget("a");
        cache.get("a", "flac", slow(&made, 10)).unwrap();
        assert_eq!(made.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_marker_lies_beside_a_file_while_it_is_written() {
        let (dir, cache) = cache(u64::MAX);
        let file = dir.path().join("a.flac");
        let seen = cache
            .get("a", "flac", |path| {
                assert_eq!(path, file);
                std::fs::write(path, b"half").unwrap();
                assert!(marker_of(path).exists());
                Ok::<_, String>(())
            })
            .map(|_| marker_of(&file).exists());
        let kept = file.exists();
        assert_eq!(seen, Ok(false), "marker stayed after success");
        assert!(kept);
    }

    #[test]
    fn a_failed_download_leaves_neither_file_nor_marker() {
        let (dir, cache) = cache(u64::MAX);
        let failed = cache.get("a", "flac", |path| {
            std::fs::write(path, b"half").unwrap();
            Err("cut off")
        });
        let left = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(failed, Err("cut off"));
        assert_eq!(left, 0);
    }

    #[test]
    fn find_waits_for_a_download_and_never_starts_one() {
        let (_dir, cache) = cache(u64::MAX);
        assert_eq!(cache.find("a", "flac"), None);

        let made = AtomicUsize::new(0);
        let (starts, started) = std::sync::mpsc::channel();
        let found = std::thread::scope(|scope| {
            scope.spawn(|| {
                let download = slow(&made, 10);
                cache.get("a", "flac", |path| {
                    starts.send(()).unwrap();
                    download(path)
                })
            });
            // The download holds its flight by now.
            started.recv().unwrap();
            cache.find("a", "flac")
        });
        assert!(found.is_some(), "did not wait for the download");
        assert_eq!(made.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_crash_leftover_is_deleted_at_start() {
        let (dir, _) = cache(u64::MAX);
        std::fs::write(dir.path().join("a.flac"), b"half").unwrap();
        std::fs::write(dir.path().join("a.flac.loading"), b"").unwrap();
        std::fs::write(dir.path().join("b.flac"), b"whole").unwrap();

        let cache = AudioCache::new(dir.path().to_path_buf(), u64::MAX);
        let made = AtomicUsize::new(0);
        cache.get("a", "flac", slow(&made, 10)).unwrap();
        let (b, gone) = (
            dir.path().join("b.flac").exists(),
            made.load(Ordering::SeqCst),
        );
        assert!(b, "a whole file was swept");
        assert_eq!(gone, 1, "the half file counted as there");
    }

    #[test]
    fn trimming_leaves_a_file_being_written() {
        let (_dir, cache) = cache(15);
        let made = AtomicUsize::new(0);
        let mut alive = false;
        cache
            .get("busy", "flac", |path| {
                std::fs::write(path, vec![1u8; 10]).unwrap();
                // Other songs land meanwhile and the cache is over its size.
                cache.get("other", "flac", slow(&made, 10)).unwrap();
                cache.get("third", "flac", slow(&made, 10)).unwrap();
                alive = path.exists();
                Ok::<_, String>(())
            })
            .unwrap();
        assert!(alive, "trimmed while it was written");
    }

    /// The ending comes from the server: `loading` does not make a song a marker.
    #[test]
    fn a_song_ending_like_a_marker_is_a_song() {
        let (dir, cache) = cache(15);
        let made = AtomicUsize::new(0);
        cache.get("x", "loading", slow(&made, 10)).unwrap();
        let swept = AudioCache::new(dir.path().to_path_buf(), 15)
            .peek("x", "loading")
            .is_none();
        std::thread::sleep(Duration::from_millis(20));
        cache.get("y", "flac", slow(&made, 10)).unwrap();
        let kept = dir.path().join("x.loading").exists();
        assert!(!swept, "swept at start");
        assert!(!kept, "never trimmed");
    }

    #[test]
    fn two_callers_finishing_together_leave_no_lock_behind() {
        // Both hold the flight; each lands. The second must see the first one gone.
        let (_dir, cache) = cache(u64::MAX);
        let (one, two) = (cache.flight("a"), cache.flight("a"));
        cache.land("a", one);
        cache.land("a", two);
        let left = cache.flights.lock().unwrap().len();
        assert_eq!(left, 0);
    }
}
