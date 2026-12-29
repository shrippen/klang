//! Fetches collections of Milkdrop presets and unpacks them into a folder, whole or not at
//! all. Knows no player, service or Qt; asks through `klang-http`.
//!
//! ```text
//!  url ──▶ into.part/pack.zip ──▶ into.part/<to>/…      each pack in turn, content checked
//!  all there: what is not ours in into ──▶ into.part,   note of ours into.part
//!             into ──▶ into.old,  into.part ──▶ into,   into.old removed
//! ```

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use klang_http::Agent;
use sha2::{Digest, Sha256};
use zip::ZipArchive;
use zip::read::ZipFile;

mod own;

use own::Note;

/// What GitHub puts before the files is left out: one folder, named after the commit.
const TOP_FOLDERS: usize = 1;
const ARCHIVE: &str = "pack.zip";
const STAGING: &str = "part";
const REPLACED: &str = "old";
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
    /// What has been unpacked.
    note: Note,
}

/// The whole collection at `into`, replacing what was there; on a failure `into` stays as it
/// was. `got` hears the bytes that have arrived, of all packs. `stop` ends it.
pub fn fetch(
    packs: &[Pack],
    into: &Path,
    limits: Limits,
    stop: &AtomicBool,
    got: &mut dyn FnMut(u64),
) -> Result<(), Failure> {
    let staging = into.with_extension(STAGING);
    restore(into)?;
    // left over from a program that ended in the middle
    remove(&staging)?;
    std::fs::create_dir_all(&staging).map_err(|e| write_failure(&e))?;

    let mut job = Job {
        limits,
        stop,
        got,
        arrived: 0,
        unpacked: 0,
        note: Note::default(),
    };
    let done = packs
        .iter()
        .try_for_each(|pack| job.take(pack, &staging))
        .and_then(|()| own::carry(into, &staging))
        .and_then(|()| job.note.write(&staging))
        .and_then(|()| replace(into, &staging));
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    done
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
        self.note.add(pack.to, sums);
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

/// A folder set aside for a swap that never happened goes back.
fn restore(into: &Path) -> Result<(), Failure> {
    let old = into.with_extension(REPLACED);
    if into.exists() || !old.exists() {
        return Ok(());
    }
    std::fs::rename(old, into).map_err(|e| write_failure(&e))
}

/// `staging` in the place of `into`.
fn replace(into: &Path, staging: &Path) -> Result<(), Failure> {
    let old = into.with_extension(REPLACED);
    remove(&old)?;
    let had = into.exists();
    if had {
        std::fs::rename(into, &old).map_err(|e| write_failure(&e))?;
    }
    if let Err(error) = std::fs::rename(staging, into) {
        if had {
            let _ = std::fs::rename(&old, into);
        }
        return Err(write_failure(&error));
    }
    if let Err(why) = remove(&old) {
        log::warn!("presets: the replaced folder stays: {why:?}");
    }
    Ok(())
}

fn remove(folder: &Path) -> Result<(), Failure> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(write_failure(&error)),
        _ => Ok(()),
    }
}

fn write_failure(error: &io::Error) -> Failure {
    match error.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Failure::Full,
        _ => Failure::Write,
    }
}

#[cfg(test)]
mod tests;
