//! Fetches collections of Milkdrop presets, each into a folder of its own, whole or not at
//! all. It never replaces or removes anything but the temporary folder of its own run.
//! Knows no player, service or Qt; asks through `klang-http`.
//!
//! ```text
//!  url ──▶ .download-…/pack.zip ──▶ .download-…/<to>/…     each pack in turn, content checked
//!  all there: .download-… ──▶ the first free of `into`, `into-2`, …
//! ```

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use klang_http::Agent;
use sha2::{Digest, Sha256};
use zip::ZipArchive;
use zip::read::ZipFile;

/// What GitHub puts before the files is left out: one folder, named after the commit.
const TOP_FOLDERS: usize = 1;
const ARCHIVE: &str = "pack.zip";
/// Begins the name of a run's temporary folder.
const TEMPORARY: &str = ".download";
const CHUNK: usize = 64 * 1024;
const OK: u16 = 200;

/// One archive of the collection.
#[derive(Clone, Debug)]
pub struct Pack {
    /// A zip with one folder at its top, as GitHub makes of a commit.
    pub url: String,
    /// The folder in the destination it is unpacked to.
    pub to: &'static str,
    /// The endings kept, lower case; everything else is left out.
    pub keep: &'static [&'static str],
    /// What must come: the SHA-256, in hex, of one line per kept file, "<its SHA-256>  <its
    /// path in the pack>", ordered by path. Of the content, since GitHub may zip a commit
    /// anew with other bytes.
    pub sha256: String,
}

/// The most an archive may bring; more is refused.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Bytes of one archive as it comes.
    pub archive: u64,
    /// Bytes of one file unpacked.
    pub file: u64,
    /// Bytes unpacked, of all packs together.
    pub total: u64,
    /// Entries of one archive.
    pub entries: usize,
}

/// Where the collection is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Came {
    pub folder: PathBuf,
    pub how: How,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Fetched,
    /// It was there before: nothing has been loaded.
    There,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unreachable,
    /// The server answered, but not with the archive.
    Refused,
    /// No space left.
    Full,
    /// Not a zip, or one that wants out of its folder or brings too much.
    Archive,
    Write,
    Stopped,
}

/// Where bytes are copied from: what comes over the network counts as progress, and a
/// failure to read it means something else than one of the archive.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Network,
    Archive,
}

/// What the packs share while they are fetched.
struct Job<'a> {
    limits: Limits,
    stop: &'a AtomicBool,
    got: &'a mut dyn FnMut(u64),
    /// Bytes arrived, and bytes unpacked, of all packs.
    arrived: u64,
    unpacked: u64,
}

/// The whole collection at `into`, or at the first of `into-2`, `into-3`, … where something
/// else has the name. One that is there already is not fetched again. `got` hears the bytes
/// that have arrived, of all packs. `stop` ends it.
pub fn fetch(
    packs: &[Pack],
    into: &Path,
    limits: Limits,
    stop: &AtomicBool,
    got: &mut dyn FnMut(u64),
) -> Result<Came, Failure> {
    if let Spot::There(folder) = spot(into, packs) {
        return Ok(Came {
            folder,
            how: How::There,
        });
    }

    let temporary = Temporary::beside(into)?;
    let mut job = Job {
        limits,
        stop,
        got,
        arrived: 0,
        unpacked: 0,
    };
    for pack in packs {
        job.take(pack, &temporary.0)?;
    }
    if stop.load(Ordering::Relaxed) {
        return Err(Failure::Stopped);
    }
    place_at(&temporary.0, into, packs)
}

/// What a name for the collection holds.
enum Spot {
    There(PathBuf),
    Free(PathBuf),
}

/// The first name from `into` on that holds the collection, or nothing at all.
fn spot(into: &Path, packs: &[Pack]) -> Spot {
    let mut folder = into.to_path_buf();
    let mut number = 1;
    loop {
        if folder.symlink_metadata().is_err() {
            return Spot::Free(folder);
        }
        if whole(&folder, packs) {
            return Spot::There(folder);
        }

        number += 1;
        let mut name = into.file_name().unwrap_or_default().to_os_string();
        name.push(format!("-{number}"));
        folder = into.with_file_name(name);
    }
}

/// Every pack's folder holds something. A run puts a collection there only as a whole.
fn whole(folder: &Path, packs: &[Pack]) -> bool {
    packs.iter().all(|pack| {
        let inside = folder.join(pack.to).read_dir();
        inside.is_ok_and(|mut entries| entries.next().is_some())
    })
}

/// Renames `temporary` to a free name; another run may take one meanwhile.
fn place_at(temporary: &Path, into: &Path, packs: &[Pack]) -> Result<Came, Failure> {
    loop {
        let folder = match spot(into, packs) {
            Spot::There(folder) => {
                return Ok(Came {
                    folder,
                    how: How::There,
                });
            }
            Spot::Free(folder) => folder,
        };
        match std::fs::rename(temporary, &folder) {
            Ok(()) => {
                return Ok(Came {
                    folder,
                    how: How::Fetched,
                });
            }
            // taken since it was looked at
            Err(_) if folder.symlink_metadata().is_ok() => continue,
            Err(error) => return Err(write_failure(&error)),
        }
    }
}

/// The folder of one run, made new; dropped, it goes, if it is still there.
struct Temporary(PathBuf);

impl Temporary {
    fn beside(into: &Path) -> Result<Temporary, Failure> {
        let home = into.parent().ok_or(Failure::Write)?;
        std::fs::create_dir_all(home).map_err(|e| write_failure(&e))?;
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let nanos = since.unwrap_or_default().as_nanos();
        let folder = home.join(format!("{TEMPORARY}-{}-{nanos}", std::process::id()));
        // fails on a folder that is there: then it is not this run's
        std::fs::create_dir(&folder).map_err(|e| write_failure(&e))?;
        Ok(Temporary(folder))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        match std::fs::remove_dir_all(&self.0) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                log::warn!("presets: the temporary folder stays: {error}");
            }
            _ => {}
        }
    }
}

impl Job<'_> {
    fn take(&mut self, pack: &Pack, staging: &Path) -> Result<(), Failure> {
        let archive = staging.join(ARCHIVE);
        self.load(&pack.url, &archive)?;
        self.unpack(&archive, staging, pack)?;
        std::fs::remove_file(&archive).map_err(|e| write_failure(&e))
    }

    fn load(&mut self, url: &str, to: &Path) -> Result<(), Failure> {
        let (reply, _) = Agent::new()
            .download(url)
            .map_err(|_| Failure::Unreachable)?;
        if reply.status().as_u16() != OK {
            return Err(Failure::Refused);
        }

        let mut from = reply.into_body().into_reader();
        let file = File::create(to).map_err(|e| write_failure(&e))?;
        let mut file = file;
        self.pour(&mut from, &mut file, self.limits.archive, Source::Network)?;
        Ok(())
    }

    /// Copies at most `most` bytes, watching `stop`; gives how many.
    fn pour(
        &mut self,
        from: &mut dyn Read,
        to: &mut dyn Write,
        most: u64,
        source: Source,
    ) -> Result<u64, Failure> {
        let mut chunk = vec![0; CHUNK];
        let mut size = 0;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Failure::Stopped);
            }
            let read = match from.read(&mut chunk) {
                Ok(0) => return Ok(size),
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) if source == Source::Network => return Err(Failure::Unreachable),
                Err(_) => return Err(Failure::Archive),
            };
            size += read as u64;
            if size > most {
                return Err(Failure::Archive);
            }
            to.write_all(&chunk[..read])
                .map_err(|e| write_failure(&e))?;
            if source == Source::Network {
                self.arrived += read as u64;
                (self.got)(self.arrived);
            }
        }
    }

    /// The kept files of `archive` into the folder of `pack`; refused unless they are what
    /// `pack` says.
    fn unpack(&mut self, archive: &Path, staging: &Path, pack: &Pack) -> Result<(), Failure> {
        let (to, keep) = (staging.join(pack.to), pack.keep);
        let mut sums = BTreeMap::new();
        let file = File::open(archive).map_err(|e| write_failure(&e))?;
        let mut zip = ZipArchive::new(file).map_err(|_| Failure::Archive)?;
        if zip.len() > self.limits.entries {
            return Err(Failure::Archive);
        }

        for index in 0..zip.len() {
            let mut entry = zip.by_index(index).map_err(|_| Failure::Archive)?;
            let Some(inside) = place(&entry, keep)? else {
                continue;
            };

            let path = to.join(&inside);
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(|e| write_failure(&e))?;
            }
            let mut file = File::create_new(&path).map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => Failure::Archive,
                _ => write_failure(&e),
            })?;
            let room = self.limits.total - self.unpacked;
            let most = self.limits.file.min(room);
            let mut summed = Summed::new(&mut file);
            self.unpacked += self.pour(&mut entry, &mut summed, most, Source::Archive)?;
            sums.insert(name_of(&inside), summed.hex());
        }

        if content(&sums) != pack.sha256 {
            return Err(Failure::Archive);
        }
        Ok(())
    }
}

/// Where `entry` goes below its pack's folder; None for what is left out. One that wants out,
/// or a link, spoils the whole archive.
fn place<R: Read>(entry: &ZipFile<R>, keep: &[&str]) -> Result<Option<PathBuf>, Failure> {
    let name = entry.enclosed_name().ok_or(Failure::Archive)?;
    // the name as it stands: GitHub writes neither, and `enclosed_name` mends both
    let odd = entry.name().map_or(true, |raw| {
        raw.starts_with('/') || raw.split('/').any(|part| part == "..")
    });
    if entry.is_symlink() || odd {
        return Err(Failure::Archive);
    }

    let inside: PathBuf = name.components().skip(TOP_FOLDERS).collect();
    let wanted = !entry.is_dir() && kept(&inside, keep);
    Ok(wanted.then_some(inside))
}

fn kept(path: &Path, keep: &[&str]) -> bool {
    let ending = path.extension().and_then(|e| e.to_str());
    ending.is_some_and(|ending| keep.iter().any(|one| ending.eq_ignore_ascii_case(one)))
}

/// A writer that sums what goes through it.
struct Summed<'a> {
    to: &'a mut dyn Write,
    sum: Sha256,
}

impl<'a> Summed<'a> {
    fn new(to: &'a mut dyn Write) -> Summed<'a> {
        Summed {
            to,
            sum: Sha256::new(),
        }
    }

    fn hex(self) -> String {
        format!("{:x}", self.sum.finalize())
    }
}

impl Write for Summed<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.to.write(bytes)?;
        self.sum.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

/// A path as it is summed and noted: parts joined by "/".
fn name_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// `Pack::sha256` of files by path with their sums.
fn content(sums: &BTreeMap<String, String>) -> String {
    let mut all = Sha256::new();
    for (path, sum) in sums {
        all.update(format!("{sum}  {path}\n"));
    }
    format!("{:x}", all.finalize())
}

fn write_failure(error: &io::Error) -> Failure {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Failure::Full,
        _ => Failure::Write,
    }
}

#[cfg(test)]
mod tests;
