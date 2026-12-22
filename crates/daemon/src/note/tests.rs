use std::fs::File;
use std::path::PathBuf;
use std::time::SystemTime;

use super::*;

const NOTE: Note = Note {
    playing: true,
    sleep: Timer::Left(540.0),
};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-note-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What is taken from `path`, and whether anything is left there.
fn taken(path: &Path) -> (Option<Note>, bool) {
    let note = take(path);
    (note, std::fs::symlink_metadata(path).is_ok())
}

#[test]
fn a_note_is_read_once() {
    let dir = folder("once");
    let path = dir.join("k.next");
    for sleep in [Timer::Off, NOTE.sleep, Timer::SongEnd] {
        let note = Note { sleep, ..NOTE };
        leave(&path, &note);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, OWNER_MODE);
        assert_eq!(taken(&path), (Some(note), false));
    }
    assert_eq!(take(&path), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_old_note_is_silence() {
    let dir = folder("old");
    let path = dir.join("k.next");
    leave(&path, &NOTE);
    let file = File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - FRESH).unwrap();
    let found = taken(&path);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(found, (None, false));
}

#[test]
fn a_link_is_silence_and_its_aim_stays() {
    let dir = folder("link");
    let (aim, path) = (dir.join("aim"), dir.join("k.next"));
    leave(&aim, &NOTE);
    std::os::unix::fs::symlink(&aim, &path).unwrap();
    let found = taken(&path);
    let aim_stays = aim.exists();
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(found, (None, false));
    assert!(aim_stays);
}

#[test]
fn a_broken_note_is_silence() {
    let dir = folder("broken");
    let path = dir.join("k.next");
    std::fs::write(&path, "playing: [not, a").unwrap();
    let found = taken(&path);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(found, (None, false));
}
