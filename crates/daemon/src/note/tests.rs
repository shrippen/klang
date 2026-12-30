use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::time::SystemTime;

use super::*;

/// The user only.
const OWNER_MODE: u32 = 0o600;

const NOTE: Note = Note {
    playing: true,
    on_air: None,
    sleep: Timer::Left(540.0),
};

/// What is taken from `path`, and whether anything is left there.
fn taken(path: &Path) -> (Option<Note>, bool) {
    let note = take(path);
    (note, std::fs::symlink_metadata(path).is_ok())
}

#[test]
fn a_note_is_read_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.next");
    for sleep in [Timer::Off, NOTE.sleep, Timer::SongEnd] {
        let note = Note { sleep, ..NOTE };
        leave(&path, &note);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, OWNER_MODE);
        assert_eq!(taken(&path), (Some(note), false));
    }
    assert_eq!(take(&path), None);
}

#[test]
fn an_old_note_is_silence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.next");
    leave(&path, &NOTE);
    let file = File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - FRESH).unwrap();
    let found = taken(&path);
    assert_eq!(found, (None, false));
}

#[test]
fn a_link_is_silence_and_its_aim_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (aim, path) = (dir.path().join("aim"), dir.path().join("k.next"));
    leave(&aim, &NOTE);
    std::os::unix::fs::symlink(&aim, &path).unwrap();
    let found = taken(&path);
    let aim_stays = aim.exists();
    assert_eq!(found, (None, false));
    assert!(aim_stays);
}

#[test]
fn a_broken_note_is_silence() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.next");
    std::fs::write(&path, "playing: [not, a").unwrap();
    let found = taken(&path);
    assert_eq!(found, (None, false));
}

#[test]
fn a_temp_file_left_behind_is_taken_over_owner_only() {
    let dir = tempfile::tempdir().unwrap();
    let (path, temp) = (dir.path().join("k.next"), dir.path().join("k.next.tmp"));
    std::fs::write(&temp, "x".repeat(10_000)).unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();

    leave(&path, &NOTE);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    let left = temp.exists();
    let found = taken(&path);
    assert_eq!(mode & 0o777, OWNER_MODE);
    assert!(!left);
    assert_eq!(found, (Some(NOTE), false));
}

/// The socket's folder is made private by who makes it; a note never makes one.
#[test]
fn a_note_makes_no_folder() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("gone");
    leave(&missing.join("k.next"), &NOTE);
    let made = missing.exists();
    assert!(!made);
}

#[test]
fn a_note_names_a_station_by_its_id_and_an_older_one_names_none() {
    let with = Note {
        on_air: Some("r-1".into()),
        ..NOTE
    };
    let text = serde_norway::to_string(&with).unwrap();
    assert_eq!(serde_norway::from_str::<Note>(&text).unwrap(), with);
    let older: Note = serde_norway::from_str("playing: true\nsleep: off\n").unwrap();
    assert_eq!(older.on_air, None);
}

/// The note goes from one version to the next: its spellings stay. A station or a timer this
/// klang cannot read brings silence, not other music or music without its end.
#[test]
fn a_note_of_another_version_keeps_what_it_can() {
    let read = |text: &str| serde_norway::from_str::<Note>(text).map_err(|why| why.to_string());
    let note = |playing, sleep, on_air: Option<&str>| {
        Ok(Note {
            playing,
            sleep,
            on_air: on_air.map(Into::into),
        })
    };

    let known = read("playing: true\nsleep: !left 540.0\non-air: r-1\nlater: 1\n");
    assert_eq!(known, note(true, NOTE.sleep, Some("r-1")));
    let station = read("playing: true\nsleep: off\non-air: [r-1]\n");
    assert_eq!(station, note(false, Timer::Off, None));
    let timer = read("playing: true\nsleep: !until 3\non-air: r-1\n");
    assert_eq!(timer, note(false, Timer::Off, None));
    let odd = read("playing: maybe\nsleep: song-end\n");
    assert_eq!(odd, note(false, Timer::SongEnd, None));
}

/// Every name in the note follows the rule of the files klang writes.
#[test]
fn its_names_are_small_letters_digits_and_dashes() {
    let note = Note {
        on_air: Some("r1".into()),
        ..NOTE
    };
    let text = serde_norway::to_string(&note).unwrap();

    let names = text.lines().filter_map(|line| line.split_once(':'));
    let odd: Vec<_> = names
        .map(|(name, _)| name)
        .filter(|name| {
            !name
                .chars()
                .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
        })
        .collect();
    assert!(odd.is_empty(), "{odd:?} in {text}");
}

/// The note goes from one klangd to the next one, which may be a later version: the file of
/// version 0.1 in `fixtures/0.1/note`.
///
/// **A red test means the note changed.** A renamed field or word: take it back. A new
/// field: the old file must still read (give the field its default below); add the new file
/// as `fixtures/<new version>/note`, let [`WRITTEN`] name it and keep reading the old one.
/// Before the first release the 0.1 file may be written anew.
const WRITTEN: &str = "0.1";

#[test]
fn the_note_of_a_version_stays() {
    let expected = Note {
        playing: true,
        sleep: Timer::Left(540.5),
        on_air: Some("demo-radio-1".into()),
    };
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(WRITTEN)
        .join("note");
    let fixed = std::fs::read_to_string(fixture).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("k.next");

    // Read once, from a fresh copy.
    std::fs::write(&path, &fixed).unwrap();
    assert_eq!(take(&path).as_ref(), Some(&expected));

    leave(&path, &expected);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), fixed);
}
