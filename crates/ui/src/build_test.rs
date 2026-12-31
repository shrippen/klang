//! The QML tests load shell and modes from their folders; the app takes only what `build.rs`
//! and `modes.yaml` list. A file left out there breaks the app alone, so they are compared.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The pages and scripts directly in `folder` (e.g. `qml/modes`), as paths from the crate.
fn files(folder: &str) -> Vec<String> {
    std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".qml") || name.ends_with(".js"))
        .map(|name| format!("{folder}/{name}"))
        .collect()
}

/// The page of each mode comes from `modes.yaml`, everything else from `build.rs`.
#[test]
fn the_build_lists_every_qml_file() {
    let build = include_str!("../build.rs");
    let modes = include_str!("../qml/modes/modes.yaml");
    let is_mode = |path: &str| {
        path.strip_prefix("qml/modes/")
            .and_then(|name| name.strip_suffix(".qml"))
            .is_some_and(|name| modes.contains(&format!("file: {name},")))
    };
    let mut missing = [files("qml"), files("qml/modes")].concat();
    missing.retain(|path| !build.contains(&format!("\"{path}\"")) && !is_mode(path));
    missing.sort();

    assert!(missing.is_empty(), "listed nowhere: {missing:?}");
}

/// The newest change among `paths`.
fn newest(paths: impl IntoIterator<Item = PathBuf>) -> SystemTime {
    let times = paths
        .into_iter()
        .map(|path| path.metadata().unwrap().modified().unwrap());
    times.max().unwrap()
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries.map(|entry| entry.unwrap().path()).collect()
}

/// Cargo watches the files `build.rs` makes. One younger than its sources counts as changed:
/// every build would then compile the whole window anew, minutes for nothing.
#[test]
fn made_files_are_as_old_as_their_sources() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = files_in(&crate_dir.join("qml/shaders"));
    sources.extend(["build.rs", "qml/modes/modes.yaml", "qml/shaders"].map(|p| crate_dir.join(p)));
    let source = newest(sources);

    let out = Path::new(env!("OUT_DIR"));
    for made in ["modes", "shaders"]
        .map(|folder| files_in(&out.join(folder)))
        .concat()
    {
        let time = made.metadata().unwrap().modified().unwrap();
        assert!(
            time <= source,
            "{} is younger than its sources",
            made.display()
        );
    }
}

/// Cargo watches this crate's folder too. What cxx-qt writes there at the first build of a
/// checkout must not count as a change at the second.
#[test]
fn the_note_for_qmlls_is_no_change() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let time = |file: &str| crate_dir.join(file).metadata().unwrap().modified().unwrap();

    assert!(
        time(".qmlls.ini") <= time("build.rs"),
        ".qmlls.ini is younger than build.rs"
    );
}
