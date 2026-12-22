//! klangd's own program file, noted at its start: a build that writes another one has
//! replaced it.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// What the kernel adds to the path of a program whose file is gone.
const DELETED: &[u8] = b" (deleted)";

#[cfg(test)]
mod tests;

/// What tells one file at a path from another.
#[derive(Debug, PartialEq)]
struct Stamp {
    device: u64,
    inode: u64,
    modified: (i64, i64),
    length: u64,
}

pub(crate) struct Program {
    path: PathBuf,
    stamp: Stamp,
}

impl Program {
    /// The running one. None: it cannot be told, and is never taken for replaced.
    pub(crate) fn running() -> Option<Program> {
        let path = std::env::current_exe()
            .inspect_err(|why| log::warn!("klangd's own path: {why}"))
            .ok()?;
        Program::at(without_deleted(&path))
    }

    fn at(path: &Path) -> Option<Program> {
        Some(Program {
            path: path.to_path_buf(),
            stamp: stamp(path)?,
        })
    }

    /// Whether another file is there now. No file, or one that cannot be read: not changed,
    /// there is nothing to start in this one's place.
    pub(crate) fn changed(&self) -> bool {
        stamp(&self.path).is_some_and(|now| now != self.stamp)
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let found = std::fs::metadata(path).ok()?;
    Some(Stamp {
        device: found.dev(),
        inode: found.ino(),
        modified: (found.mtime(), found.mtime_nsec()),
        length: found.len(),
    })
}

fn without_deleted(path: &Path) -> &Path {
    let bytes = path.as_os_str().as_bytes();
    let kept = bytes.strip_suffix(DELETED).unwrap_or(bytes);
    Path::new(OsStr::from_bytes(kept))
}
