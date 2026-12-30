use std::ffi::OsString;
use std::path::{Path, PathBuf};

use klang_wire::World;

use super::file;

fn at(world: World, set: Option<&str>) -> PathBuf {
    file(world, set.map(OsString::from), OsString::from("/home/x"))
}

// The player's rule (`klang_player::settings_path`): an empty or relative value is not set.
#[test]
fn the_window_file_lies_beside_the_players_settings() {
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

/// A `Settings` without a `location` would go back to Qt's own place.
#[test]
fn every_settings_object_names_the_window_file() {
    let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut bare = Vec::new();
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
                let placed = lines[at + 1..]
                    .iter()
                    .take_while(|line| **line != "}")
                    .any(|line| line.starts_with("location:") && line.contains("memoryFile"));
                if !placed {
                    bare.push(format!("{}:{}", path.display(), at + 1));
                }
            }
        }
    }

    assert!(bare.is_empty(), "no memoryFile: {bare:?}");
}
