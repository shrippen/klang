//! The presets found in some folders.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{hash, known, walk};

/// Folders below a root that are still read.
const MAX_DEPTH: usize = 8;
const MAX_PRESETS: usize = 20_000;
const ENDINGS: [&str; 2] = ["milk", "milk2"];
/// The largest preset of Cream of the Crop has 168 kB, of projectM's collection 36 kB. No
/// larger, because a `Show` that is dropped waits for the preset being prepared.
pub(crate) const MAX_BYTES: u64 = 256 * 1024;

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
    /// `hash::content` of the text.
    content: u64,
}

impl Preset {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The name of its content, the same wherever the file lies and on every machine:
    /// FNV-1a 64 as 16 hex digits, CRLF taken as LF. Favorites are kept by it.
    pub fn fingerprint(&self) -> String {
        format!("{:016x}", self.content)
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
    cut: bool,
}

impl Shelf {
    /// The presets below `roots`, each text once. What cannot be read is passed over, and no
    /// link leads out of a root (`walk.rs`).
    ///
    /// Reads every file: a collection takes a while, so call it on a thread of its own.
    pub fn scan(roots: &[PathBuf]) -> Shelf {
        Shelf::scan_within(roots, walk::MAX_ENTRIES)
    }

    fn scan_within(roots: &[PathBuf], entries: usize) -> Shelf {
        let mut scan = Scan::default();
        let mut cut = false;
        for root in roots {
            cut |= !walk::files(root, MAX_DEPTH, entries, &mut |path| scan.file(root, path));
        }
        rank(&mut scan.presets);
        Shelf {
            presets: scan.presets,
            cut,
        }
    }

    pub fn presets(&self) -> &[Preset] {
        &self.presets
    }

    /// A root held too much to look at all of it: presets may be missing.
    pub fn cut(&self) -> bool {
        self.cut
    }

    pub fn find(&self, path: &Path) -> Option<usize> {
        self.presets.iter().position(|p| p.path == path)
    }
}

#[derive(Default)]
struct Scan {
    presets: Vec<Preset>,
    /// Hashes of the texts taken.
    texts: HashSet<u64>,
}

impl Scan {
    fn file(&mut self, root: &Path, path: &Path) {
        if self.presets.len() >= MAX_PRESETS {
            return;
        }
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
            content: hash,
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
                content: 0,
            })
            .collect();
        rank(&mut presets);
        presets.iter().map(Preset::motion).collect()
    }

    // Favorites are kept by it: the value stays over releases and machines.
    #[test]
    fn the_fingerprint_is_of_the_content() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.milk"), "zoom=3\r\n").unwrap();
        let shelf = Shelf::scan(&[folder.path().into()]);
        assert_eq!(shelf.presets()[0].fingerprint(), "3a087d7e5f524da0");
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

    #[test]
    fn a_full_folder_leaves_the_next_its_search() {
        let full = tempfile::tempdir().unwrap();
        for name in ["a", "b", "c", "d"] {
            fs::write(full.path().join(name), "x").unwrap();
        }
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("one.milk"), "zoom=1.0\n").unwrap();
        let shelf = Shelf::scan_within(&[full.path().into(), other.path().into()], 3);
        assert_eq!(shelf.presets().len(), 1);
    }
}
