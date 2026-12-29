//! Which files of the folder are ours: a note written beside them says what was unpacked,
//! with each file's sum. All else, also a file of ours changed since, is the person's and
//! goes over into the next state of the folder.

use std::collections::BTreeMap;
use std::fs::{File, Metadata};
use std::io;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{Failure, name_of, write_failure};

const NOTE: &str = "klang-files.yaml";

/// The files unpacked, by path in the folder, with their SHA-256 in hex.
#[derive(Default)]
pub(crate) struct Note(BTreeMap<String, String>);

impl Note {
    pub(crate) fn add(&mut self, folder: &str, sums: BTreeMap<String, String>) {
        for (path, sum) in sums {
            self.0.insert(name_of(&Path::new(folder).join(path)), sum);
        }
    }

    pub(crate) fn write(&self, folder: &Path) -> Result<(), Failure> {
        let text = serde_norway::to_string(&self.0).map_err(|_| Failure::Write)?;
        std::fs::write(folder.join(NOTE), text).map_err(|e| write_failure(&e))
    }

    /// Empty without a note that reads: then nothing counts as ours.
    fn read(folder: &Path) -> Note {
        let text = std::fs::read_to_string(folder.join(NOTE)).unwrap_or_default();
        Note(serde_norway::from_str(&text).unwrap_or_default())
    }

    fn made(&self, name: &str, path: &Path) -> bool {
        self.0.get(name).is_some_and(|sum| {
            // one that cannot be read is kept
            sum_of(path).is_ok_and(|found| found == *sum)
        })
    }
}

fn sum_of(path: &Path) -> io::Result<String> {
    let mut sum = Sha256::new();
    io::copy(&mut File::open(path)?, &mut sum)?;
    Ok(format!("{:x}", sum.finalize()))
}

/// Puts what is the person's in `from` into `to`, over a file of ours at the same path.
/// `from` stays as it is.
pub(crate) fn carry(from: &Path, to: &Path) -> Result<(), Failure> {
    if !from.exists() {
        return Ok(());
    }
    let note = Note::read(from);
    let mut open = vec![from.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in std::fs::read_dir(folder).map_err(|e| write_failure(&e))? {
            let path = entry.map_err(|e| write_failure(&e))?.path();
            let kind = std::fs::symlink_metadata(&path).map_err(|e| write_failure(&e))?;
            if kind.is_dir() {
                open.push(path);
                continue;
            }
            let Ok(inside) = path.strip_prefix(from) else {
                continue;
            };
            let name = name_of(inside);
            if name == NOTE || kind.is_file() && note.made(&name, &path) {
                continue;
            }
            put(&path, &kind, &to.join(inside)).map_err(|e| write_failure(&e))?;
        }
    }
    Ok(())
}

/// The same file at `there`: a second name for it where the disk can, else a copy.
fn put(path: &Path, kind: &Metadata, there: &Path) -> io::Result<()> {
    if let Some(folder) = there.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match std::fs::remove_file(there) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if kind.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(path)?, there);
    }
    std::fs::hard_link(path, there).or_else(|_| std::fs::copy(path, there).map(drop))
}
