//! The QML tests load shell and modes from their folders; the app takes only what `build.rs`
//! and `modes.yaml` list. A file left out there breaks the app alone, so they are compared.

use std::path::Path;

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
