use std::ffi::OsString;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::{World, socket_in};

/// A fresh runtime folder of one test.
fn runtime(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-place-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn set(text: &str) -> Option<OsString> {
    Some(text.into())
}

fn mode(path: &std::path::Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_named_socket_wins_and_an_empty_name_does_not_count() {
    let dir = runtime("named");
    let named = socket_in(
        World::Person,
        set("/named/k.sock"),
        Some(dir.clone().into()),
    );
    let empty = socket_in(World::Person, set(""), Some(dir.clone().into()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(named.unwrap(), PathBuf::from("/named/k.sock"));
    assert_eq!(empty.unwrap(), dir.join("klang/klang.sock"));
}

#[test]
fn without_either_the_error_names_both() {
    for runtime in [None, set("")] {
        let why = socket_in(World::Person, None, runtime)
            .unwrap_err()
            .to_string();
        assert!(why.contains("KLANG_SOCKET"), "{why}");
        assert!(why.contains("XDG_RUNTIME_DIR"), "{why}");
    }
}

#[test]
fn the_folder_is_made_for_the_user_alone_and_kept() {
    let dir = runtime("made");
    let first = socket_in(World::Person, None, Some(dir.clone().into()));
    let again = socket_in(World::Person, None, Some(dir.clone().into()));
    let made = std::fs::metadata(dir.join("klang"));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(first.unwrap(), again.unwrap());
    assert_eq!(made.unwrap().permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_folder_open_to_others_is_refused() {
    let dir = runtime("open");
    std::fs::create_dir(dir.join("klang")).unwrap();
    mode(&dir.join("klang"), 0o750);
    let got = socket_in(World::Person, None, Some(dir.clone().into()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got.unwrap_err().kind(), ErrorKind::PermissionDenied);
}

#[test]
fn a_link_for_a_folder_is_refused() {
    let dir = runtime("link");
    std::fs::create_dir(dir.join("elsewhere")).unwrap();
    mode(&dir.join("elsewhere"), 0o700);
    std::os::unix::fs::symlink(dir.join("elsewhere"), dir.join("klang")).unwrap();
    let got = socket_in(World::Person, None, Some(dir.clone().into()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got.unwrap_err().kind(), ErrorKind::PermissionDenied);
}

/// Else a demo started beside the person's klang would only raise its window.
#[test]
fn the_demo_has_a_socket_of_its_own() {
    let dir = runtime("demo");
    let person = socket_in(World::Person, None, Some(dir.clone().into()));
    let demo = socket_in(World::Demo, None, Some(dir.clone().into()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(person.unwrap(), demo.unwrap());
}
