use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;

use klang_milkdrop::{Motion, Shelf};

fn put(folder: &Path, name: impl AsRef<Path>, text: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join(name), text).unwrap();
}

fn names(shelf: &Shelf) -> Vec<(&str, &str)> {
    shelf
        .presets()
        .iter()
        .map(|p| (p.group(), p.name()))
        .collect()
}

#[test]
fn finds_presets_below_the_roots() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), "one.milk", "zoom=1.0\n");
    put(&root.path().join("deep/er"), "Two.MILK", "zoom=1.1\n");
    put(&root.path().join("deep"), "three.milk2", "zoom=1.2\n");
    put(root.path(), "notes.txt", "zoom=1.3\n");
    let shelf = Shelf::scan(&[root.path().into()]);
    assert_eq!(
        names(&shelf),
        [("deep/er", "Two"), ("deep", "three"), ("", "one")]
    );
    assert_eq!(shelf.find(&root.path().join("one.milk")), Some(2));
}

#[test]
fn the_same_text_counts_once() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), "a.milk", "zoom=1.0\n");
    put(&root.path().join("copy"), "b.milk", "zoom=1.0\n");
    put(&root.path().join("dos"), "c.milk", "zoom=1.0\r\n");
    let shelf = Shelf::scan(&[root.path().into(), root.path().into()]);
    assert_eq!(shelf.presets().len(), 1);
}

#[test]
fn links_do_not_go_round() {
    let root = tempfile::tempdir().unwrap();
    put(&root.path().join("a"), "x.milk", "zoom=1.0\n");
    symlink(root.path(), root.path().join("a/back")).unwrap();
    symlink(root.path().join("a"), root.path().join("again")).unwrap();
    symlink(root.path().join("gone"), root.path().join("dead.milk")).unwrap();
    assert_eq!(Shelf::scan(&[root.path().into()]).presets().len(), 1);
}

#[test]
fn what_cannot_be_read_is_passed_over() {
    let root = tempfile::tempdir().unwrap();
    put(
        root.path(),
        OsStr::from_bytes(b"\xff\xfe.milk"),
        "zoom=1.0\n",
    );
    put(root.path(), "huge.milk", &"x".repeat(2 * 1024 * 1024));
    put(root.path(), "empty.milk", "");
    fs::create_dir(root.path().join("folder.milk")).unwrap();
    // a pipe would block whoever reads it
    let pipe = root.path().join("pipe.milk");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );
    let shelf = Shelf::scan(&[root.path().into(), root.path().join("missing")]);
    assert_eq!(names(&shelf), [("", "\u{fffd}\u{fffd}")]);
}

#[test]
fn too_deep_is_not_read() {
    let root = tempfile::tempdir().unwrap();
    put(
        &root.path().join("1/2/3/4/5/6/7/8"),
        "in.milk",
        "zoom=1.0\n",
    );
    put(
        &root.path().join("1/2/3/4/5/6/7/8/9"),
        "out.milk",
        "zoom=1.1\n",
    );
    let shelf = Shelf::scan(&[root.path().into()]);
    assert_eq!(
        shelf.presets().iter().map(|p| p.name()).collect::<Vec<_>>(),
        ["in"]
    );
}

#[test]
fn a_preset_of_no_known_collection_has_no_motion() {
    let root = tempfile::tempdir().unwrap();
    put(root.path(), "a.milk", "zoom=1.000\n");
    assert_eq!(
        Shelf::scan(&[root.path().into()]).presets()[0].motion(),
        Motion::Unknown
    );
}
