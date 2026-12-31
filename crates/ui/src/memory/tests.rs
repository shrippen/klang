use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use klang_wire::World;

use super::{file, keep_private, own};

fn at(world: World, set: Option<&str>) -> PathBuf {
    file(world, set.map(OsString::from), OsString::from("/home/x"))
}

// The player's rule (`klang_player::settings_path`): an empty or relative value is not set.
#[test]
fn the_window_file_lies_beside_the_players_settings() {
    assert_eq!(super::CONFIG_HOME, "XDG_CONFIG_HOME");

    for set in [None, Some(""), Some("relative/dir")] {
        assert_eq!(
            at(World::Person, set),
            PathBuf::from("/home/x/.config/klang/window.conf"),
            "{set:?}"
        );
    }
    assert_eq!(
        at(World::Person, Some("/cfg")),
        PathBuf::from("/cfg/klang/window.conf")
    );
}

#[test]
fn the_demo_keeps_its_own_file() {
    assert_eq!(
        at(World::Demo, Some("/cfg")),
        PathBuf::from("/cfg/klang/window-demo.conf")
    );
}

/// The permission bits of what `path` leads to.
fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

// It holds song ids, and Qt would make it for everyone to read.
#[test]
fn the_window_file_is_its_owners_alone() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("klang/window.conf");
    keep_private(&missing);
    assert_eq!(mode(&missing), 0o600);

    std::fs::write(&missing, "[ui]\n").unwrap();
    std::fs::set_permissions(&missing, Permissions::from_mode(0o644)).unwrap();
    keep_private(&missing);
    assert_eq!(mode(&missing), 0o600);
    assert_eq!(std::fs::read_to_string(&missing).unwrap(), "[ui]\n");
}

#[test]
fn a_linked_window_file_stays_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let (target, link) = (dir.path().join("dotfiles"), dir.path().join("window.conf"));
    std::os::unix::fs::symlink(&target, &link).unwrap();

    keep_private(&link);

    assert!(link.is_symlink());
    assert_eq!(mode(&target), 0o600);
}

#[test]
fn a_window_file_that_cannot_be_made_does_not_stop_klang() {
    let dir = tempfile::tempdir().unwrap();
    let in_the_way = dir.path().join("klang");
    std::fs::write(&in_the_way, "").unwrap();

    keep_private(&in_the_way.join("window.conf"));
}

// A test that builds a window must not touch the person's file.
#[test]
fn tests_have_a_window_file_of_their_own() {
    let file = own(World::Person);
    let base = format!("klang-ui-test-{}", std::process::id());
    assert!(
        file.starts_with(std::env::temp_dir().join(base)),
        "{}",
        file.display()
    );
}

/// A `Settings` object in the QML: where it stands and the lines between its braces.
struct Block {
    at: String,
    lines: Vec<String>,
}

fn settings_blocks() -> Vec<Block> {
    let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut blocks = Vec::new();
    for folder in [qml.clone(), qml.join("modes")] {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "qml") {
                continue;
            }

            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            for (at, line) in lines.iter().enumerate() {
                if !line.ends_with("Settings {") || line.contains("MilkdropSettings") {
                    continue;
                }
                let inside = lines[at + 1..].iter().take_while(|line| **line != "}");
                blocks.push(Block {
                    at: format!("{}:{}", path.display(), at + 1),
                    lines: inside.map(|line| line.to_string()).collect(),
                });
            }
        }
    }
    blocks
}

/// A `Settings` without a `location` would go back to Qt's own place.
#[test]
fn every_settings_object_names_the_window_file() {
    let bare: Vec<_> = settings_blocks()
        .into_iter()
        .filter(|block| {
            !block
                .lines
                .iter()
                .any(|line| line.starts_with("location:") && line.contains("memoryFile"))
        })
        .map(|block| block.at)
        .collect();

    assert!(bare.is_empty(), "no memoryFile: {bare:?}");
}

/// What the window keeps, as version 0.1 wrote it: `fixtures/0.1/window.conf`, with every
/// value unlike its default. Held here are the names; that the pages read what the person made
/// (constellations, cuts, filters, pattern, ashes), `qml/tests/tst_memory_kept.qml` holds.
///
/// **A red test means the file changed.** A renamed or removed property or category: take it
/// back, people's files hold the old one. A new property: add the file as
/// `fixtures/<new version>/window.conf`, point [`WRITTEN`] at it and keep the old one, whose
/// names must stay declared. Before the first release the 0.1 file may be written anew.
const VERSIONS: [&str; 1] = ["0.1"];
const WRITTEN: &str = "0.1";

/// `category/name` and the value of each line of the file of `version`.
fn kept(version: &str) -> BTreeMap<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(version)
        .join(super::FILE);
    let text = std::fs::read_to_string(path).unwrap();
    let mut category = "";
    let mut kept = BTreeMap::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('[') {
            category = name.trim_end_matches(']');
        } else if let Some((name, value)) = line.split_once('=') {
            kept.insert(format!("{category}/{name}"), value.trim_matches('"').into());
        }
    }
    kept
}

/// `category/name` and the default of each property the QML keeps.
fn declared() -> BTreeSet<(String, String)> {
    let mut declared = BTreeSet::new();
    for block in settings_blocks() {
        let category = block
            .lines
            .iter()
            .find_map(|line| line.strip_prefix("category:"))
            .unwrap_or_else(|| panic!("no category: {}", block.at));
        let category = category.trim().trim_matches('"');
        for line in &block.lines {
            let Some(property) = line.strip_prefix("property ") else {
                continue;
            };
            let (head, default) = property.split_once(':').expect("a default");
            let name = head.split_whitespace().last().unwrap();
            let default = default.trim().trim_matches('"');
            declared.insert((format!("{category}/{name}"), default.to_string()));
        }
    }
    declared
}

#[test]
fn the_window_file_keeps_its_names() {
    let declared = declared();
    let names: BTreeSet<&String> = declared.iter().map(|(name, _)| name).collect();
    for version in VERSIONS {
        let kept = kept(version);
        let gone: Vec<_> = kept.keys().filter(|name| !names.contains(name)).collect();
        assert!(gone.is_empty(), "{version}: no longer read: {gone:?}");
    }

    let newest = kept(WRITTEN);
    let missing: Vec<_> = names
        .iter()
        .filter(|name| !newest.contains_key(**name))
        .collect();
    assert!(missing.is_empty(), "not in {WRITTEN}: {missing:?}");

    let unsaid: Vec<_> = declared
        .iter()
        .filter(|(name, default)| newest.get(name) == Some(default))
        .collect();
    assert!(unsaid.is_empty(), "the default in {WRITTEN}: {unsaid:?}");
}
