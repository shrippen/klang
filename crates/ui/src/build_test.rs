//! The QML tests load the shell from its folder; the app takes only what `build.rs` lists.
//! A file left out there breaks the app alone, so the two are compared here.

use std::path::Path;

/// Every page and script of the shell, except those that belong to tests.
#[test]
fn the_build_lists_every_shell_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let build = std::fs::read_to_string(root.join("build.rs")).unwrap();
    let mut missing: Vec<String> = std::fs::read_dir(root.join("qml"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".qml") || name.ends_with(".js"))
        .filter(|name| !build.contains(&format!("\"qml/{name}\"")))
        .collect();
    missing.sort();

    assert!(missing.is_empty(), "not in build.rs: {missing:?}");
}
