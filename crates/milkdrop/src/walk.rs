//! The files below a folder a collection lies in, without leaving it.

use std::fs;
use std::path::{Path, PathBuf};

/// Entries looked at below one folder chosen, so that a huge one chosen by mistake ends:
/// Cream of the Crop has 10,000.
pub(crate) const MAX_ENTRIES: usize = 100_000;

/// Calls `found` for each file below `root`, those in folders first, each by name: the same
/// order every time. Links to folders are not followed, links to files only where they stay
/// below `root`. Folders `depth` deep are still read, and no more than `entries` entries.
/// What cannot be read is passed over. False, with a warning, where `entries` were too few.
pub(crate) fn files(
    root: &Path,
    depth: usize,
    entries: usize,
    found: &mut dyn FnMut(&Path),
) -> bool {
    files_until(root, depth, entries, &|| false, found)
}

/// As `files`, ended early once `stop` says so.
pub(crate) fn files_until(
    root: &Path,
    depth: usize,
    entries: usize,
    stop: &dyn Fn() -> bool,
    found: &mut dyn FnMut(&Path),
) -> bool {
    let Ok(real) = root.canonicalize() else {
        return true;
    };
    let mut walk = Walk {
        real,
        left: entries,
        cut: false,
        stop,
        found,
    };
    walk.folder(root, depth);
    if walk.cut {
        log::warn!(
            "{}: more than {entries} entries, the rest is not looked at",
            root.display()
        );
    }
    !walk.cut
}

struct Walk<'a> {
    /// The root with no link in its path.
    real: PathBuf,
    left: usize,
    cut: bool,
    stop: &'a dyn Fn() -> bool,
    found: &'a mut dyn FnMut(&Path),
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Folder,
    File,
}

impl Walk<'_> {
    fn folder(&mut self, folder: &Path, depth: usize) {
        let Ok(entries) = fs::read_dir(folder) else {
            log::warn!("presets: cannot read {}", folder.display());
            return;
        };
        let mut inside: Vec<(Kind, PathBuf)> = Vec::new();
        for entry in entries {
            if (self.stop)() {
                return;
            }
            if self.left == 0 {
                self.cut = true;
                break;
            }
            self.left -= 1;
            let Ok(entry) = entry else {
                continue;
            };
            if let Some(kind) = self.kind(&entry) {
                inside.push((kind, entry.path()));
            }
        }
        inside.sort();

        for (kind, path) in inside {
            if (self.stop)() {
                return;
            }
            match kind {
                Kind::File => (self.found)(&path),
                Kind::Folder if depth > 0 => self.folder(&path, depth - 1),
                Kind::Folder => {}
            }
        }
    }

    /// None for what is left alone.
    fn kind(&self, entry: &fs::DirEntry) -> Option<Kind> {
        let kind = entry.file_type().ok()?;
        if kind.is_dir() {
            return Some(Kind::Folder);
        }
        if !kind.is_symlink() {
            return Some(Kind::File);
        }
        let target = entry.path().canonicalize().ok()?;
        (target.is_file() && target.starts_with(&self.real)).then_some(Kind::File)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_entries_than_the_budget() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("more")).unwrap();
        for name in ["a", "b", "c", "more/d", "more/e"] {
            fs::write(root.path().join(name), "x").unwrap();
        }
        let mut found = 0;
        assert!(!files(root.path(), 8, 3, &mut |_| found += 1));
        assert!(found <= 3, "{found}");
        assert!(files(root.path(), 8, 6, &mut |_| {}));
    }
}
