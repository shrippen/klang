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
fn links_do_not_lead_out_of_the_folder() {
    let outside = tempfile::tempdir().unwrap();
    put(outside.path(), "far.milk", "zoom=1.0\n");
    put(&outside.path().join("more"), "farther.milk", "zoom=1.1\n");
    let root = tempfile::tempdir().unwrap();
    put(&root.path().join("in"), "near.milk", "zoom=1.2\n");
    symlink(outside.path(), root.path().join("folder")).unwrap();
    symlink(
        outside.path().join("far.milk"),
        root.path().join("file.milk"),
    )
    .unwrap();
    let shelf = Shelf::scan(&[root.path().into()]);
    assert_eq!(names(&shelf), [("in", "near")]);
}

/// A collection may name a preset twice; and the folder chosen may itself be a link.
#[test]
fn a_link_to_a_file_inside_counts() {
    let root = tempfile::tempdir().unwrap();
    put(&root.path().join("real/deep"), "x.data", "zoom=1.0\n");
    symlink("deep/x.data", root.path().join("real/named.milk")).unwrap();
    symlink(root.path().join("real"), root.path().join("chosen")).unwrap();
    let shelf = Shelf::scan(&[root.path().join("chosen")]);
    assert_eq!(names(&shelf), [("", "named")]);
}

#[test]
fn what_cannot_be_read_is_passed_over() {
    let root = tempfile::tempdir().unwrap();
    // not every filesystem takes a name that is no UTF-8 (ZFS may refuse it)
    let odd = root.path().join(OsStr::from_bytes(b"\xff\xfe.milk"));
    let odd_name = fs::write(odd, "zoom=1.0\n").is_ok();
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
    let expected: &[_] = match odd_name {
        true => &[("", "\u{fffd}\u{fffd}")],
        false => &[],
    };
    assert_eq!(names(&shelf), expected);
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
