//! The files below a folder a collection lies in, without leaving it.

use std::fs;
use std::path::{Path, PathBuf};

/// Entries one scan looks at, so that a huge folder chosen by mistake ends: Cream of the Crop
/// has 10,000.
pub(crate) const MAX_ENTRIES: usize = 100_000;

/// Calls `found` for each file below `root`, those in folders first, each by name: the same
/// order every time. Links to folders are not followed, links to files only where they stay
/// below `root`. Folders `depth` deep are still read, and no more entries than `budget`,
/// which is counted down. What cannot be read is passed over.
pub(crate) fn files(root: &Path, depth: usize, budget: &mut usize, found: &mut dyn FnMut(&Path)) {
    let Ok(real) = root.canonicalize() else {
        return;
    };
    Walk {
        real,
        budget,
        found,
    }
    .folder(root, depth);
}

struct Walk<'a> {
    /// The root with no link in its path.
    real: PathBuf,
    budget: &'a mut usize,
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
            if *self.budget == 0 {
                break;
            }
            *self.budget -= 1;
            let Ok(entry) = entry else {
                continue;
            };
            if let Some(kind) = self.kind(&entry) {
                inside.push((kind, entry.path()));
            }
        }
        inside.sort();

        for (kind, path) in inside {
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
        let mut budget = 3;
        let mut found = 0;
        files(root.path(), 8, &mut budget, &mut |_| found += 1);
        assert!(found <= 3, "{found}");
        assert_eq!(budget, 0);
    }
}
