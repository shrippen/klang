//! The presets found in some folders.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{hash, known};

/// Folders below a root that are still read.
const MAX_DEPTH: usize = 8;
const MAX_PRESETS: usize = 20_000;
const ENDINGS: [&str; 2] = ["milk", "milk2"];
/// The largest preset in projectM's collection has 36 kB.
pub(crate) const MAX_BYTES: u64 = 1024 * 1024;

/// What is known about how a preset moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Of no known collection.
    Unknown,
    /// Measured to show nothing or to stand still: not chosen on its own.
    Still,
    /// How restless it looks, 0..1.
    Measured(f32),
}

pub struct Preset {
    path: PathBuf,
    name: String,
    group: String,
    motion: Motion,
}

impl Preset {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file name without its ending.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder below the root, empty for the root itself.
    pub fn group(&self) -> &str {
        &self.group
    }

    /// A measured one has its rank among the measured ones of the shelf.
    pub fn motion(&self) -> Motion {
        self.motion
    }
}

pub struct Shelf {
    presets: Vec<Preset>,
}

impl Shelf {
    /// The presets below `roots`, each text once. What cannot be read is passed over.
    pub fn scan(roots: &[PathBuf]) -> Shelf {
        let mut scan = Scan::default();
        for root in roots {
            scan.folder(root, root, 0);
        }
        rank(&mut scan.presets);
        Shelf {
            presets: scan.presets,
        }
    }

    pub fn presets(&self) -> &[Preset] {
        &self.presets
    }

    pub fn find(&self, path: &Path) -> Option<usize> {
        self.presets.iter().position(|p| p.path == path)
    }
}

#[derive(Default)]
struct Scan {
    presets: Vec<Preset>,
    /// Folders read, by their real path: links may lead back.
    folders: HashSet<PathBuf>,
    /// Hashes of the texts taken.
    texts: HashSet<u64>,
}

impl Scan {
    fn folder(&mut self, root: &Path, folder: &Path, depth: usize) {
        let Ok(real) = folder.canonicalize() else {
            return;
        };
        if !self.folders.insert(real) {
            return;
        }
        let Ok(entries) = fs::read_dir(folder) else {
            log::warn!("presets: cannot read {}", folder.display());
            return;
        };
        let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
        // Folders first, then files, each by name: the same shelf every time.
        paths.sort_by_cached_key(|p| (!p.is_dir(), p.clone()));
        for path in paths {
            if self.presets.len() >= MAX_PRESETS {
                return;
            }
            if path.is_dir() {
                if depth < MAX_DEPTH {
                    self.folder(root, &path, depth + 1);
                }
                continue;
            }
            self.file(root, &path);
        }
    }

    fn file(&mut self, root: &Path, path: &Path) {
        let ending = path.extension().unwrap_or_default();
        if !ENDINGS.iter().any(|e| ending.eq_ignore_ascii_case(e)) {
            return;
        }
        let Some(text) = read(path) else {
            return;
        };
        let hash = hash::content(&text);
        if !self.texts.insert(hash) {
            return;
        }
        let folder = path.parent().and_then(|p| p.strip_prefix(root).ok());
        self.presets.push(Preset {
            path: path.to_path_buf(),
            name: path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            group: folder.unwrap_or(Path::new("")).to_string_lossy().into(),
            motion: known::motion(hash),
        });
    }
}

/// The text of a preset: a plain file that is not empty and not too large. A pipe or a
/// device would block, so those are not even opened.
pub(crate) fn read(path: &Path) -> Option<Vec<u8>> {
    let kind = fs::metadata(path).ok()?;
    if !kind.is_file() || kind.len() == 0 || kind.len() > MAX_BYTES {
        return None;
    }
    let mut text = Vec::new();
    // the file may have grown since
    let file = fs::File::open(path).ok()?;
    file.take(MAX_BYTES).read_to_end(&mut text).ok()?;
    Some(text)
}

/// Turns the measured values into ranks 0..1 among those of this shelf; equal ones share
/// one, a single one stands in the middle.
fn rank(presets: &mut [Preset]) {
    let mut known: Vec<f32> = presets
        .iter()
        .filter_map(|p| match p.motion {
            Motion::Measured(value) => Some(value),
            Motion::Unknown | Motion::Still => None,
        })
        .collect();
    known.sort_by(f32::total_cmp);
    let last = known.len().saturating_sub(1) as f32;

    for preset in presets {
        let Motion::Measured(value) = preset.motion else {
            continue;
        };
        let below = known.partition_point(|k| k.total_cmp(&value).is_lt());
        let upto = known.partition_point(|k| k.total_cmp(&value).is_le());
        preset.motion = Motion::Measured(match last == 0.0 {
            true => 0.5,
            false => (below + upto - 1) as f32 / 2.0 / last,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Motion::{Measured, Still, Unknown};

    fn ranked(motion: &[Motion]) -> Vec<Motion> {
        let mut presets: Vec<Preset> = motion
            .iter()
            .map(|&motion| Preset {
                path: PathBuf::new(),
                name: String::new(),
                group: String::new(),
                motion,
            })
            .collect();
        rank(&mut presets);
        presets.iter().map(Preset::motion).collect()
    }

    #[test]
    fn ranks_among_the_measured_only() {
        let got = ranked(&[Measured(0.9), Unknown, Measured(0.1), Still, Measured(0.2)]);
        let expected = [Measured(1.0), Unknown, Measured(0.0), Still, Measured(0.5)];
        assert_eq!(got, expected);
    }

    #[test]
    fn equal_values_share_a_rank() {
        assert_eq!(ranked(&[Measured(0.3), Measured(0.3)]), [Measured(0.5); 2]);
        assert_eq!(ranked(&[Measured(0.3), Unknown]), [Measured(0.5), Unknown]);
    }
}
