use std::os::unix::fs::PermissionsExt;

use klang_radiobrowser::{Kind, Wire};

use super::*;

/// A file with all klang writes and what it does not know.
const FULL: &str = "version: 2
stations:
- id: a
  name: Hafenfunk
  place-id: town/DE/Nordhafen@53.55,9.99
  place: Northport
  place-german: Nordhafen
  country: DE
  volume: 3
- id: b
  name: 'Ferry: #1'
  place-id: country/NO/Norway
  place: Norway
  country: NO
- kind: folder
  name: Jazz
sorted-by: hand
";

fn place(id: &str) -> Place {
    Place {
        id: format!("town/DE/{id}"),
        kind: Kind::Town,
        name: id.into(),
        german: None,
        country: "DE".into(),
        lat: 0.0,
        lon: 0.0,
        stations: Vec::new(),
    }
}

fn station(id: &str, also: &[&str]) -> Station {
    Station {
        id: id.into(),
        also: also.iter().map(|id| id.to_string()).collect(),
        name: format!("Radio {id}"),
        url: "https://radio.invalid/secret-address".into(),
        wire: Wire::Secure,
        codec: "MP3".into(),
        bitrate: 128,
        tags: String::new(),
        country: "DE".into(),
        popularity: 1,
        place: 0,
    }
}

fn folder() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("new").join(FILE);
    (dir, file)
}

fn ids(list: &Favourites) -> Vec<String> {
    list.kept().into_iter().map(|kept| kept.id).collect()
}

#[test]
fn kept_newest_first_over_a_restart_and_without_an_address() {
    let (_dir, file) = folder();
    let list = Favourites::open(file.clone());
    list.keep(&station("a", &[]), &place("x"));
    list.keep(&station("b", &[]), &place("y"));

    let back = Favourites::open(file.clone());
    assert_eq!(ids(&back), ["b", "a"]);
    let first = &back.kept()[0];
    assert_eq!(
        (first.name.as_str(), first.place_id.as_str()),
        ("Radio b", "town/DE/y")
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("version: 1\n"), "{text}");
    assert!(!text.contains("invalid"), "an address: {text}");
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn dropped_and_kept_once() {
    let (_dir, file) = folder();
    let list = Favourites::open(file.clone());
    list.keep(&station("a", &[]), &place("x"));
    list.keep(&station("b", &[]), &place("y"));
    list.keep(&station("a", &[]), &place("x"));
    assert_eq!(ids(&list), ["b", "a"], "where it was");
    list.forget("a");
    list.forget("never-kept");
    assert_eq!(ids(&Favourites::open(file)), ["b"]);
}

/// Kept under an id that is no longer the station's first: one entry, under the new one.
#[test]
fn another_id_of_the_station_is_the_same_entry() {
    let (_dir, file) = folder();
    let list = Favourites::open(file);
    list.keep(&station("old", &[]), &place("x"));
    list.keep(&station("new", &["old"]), &place("x"));
    assert_eq!(ids(&list), ["new"]);
}

#[test]
fn what_klang_does_not_know_stays_in_the_file() {
    let (_dir, file) = folder();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, FULL).unwrap();
    let list = Favourites::open(file.clone());
    assert_eq!(ids(&list), ["a", "b"], "the folder is not a station");
    assert_eq!(list.kept()[1].country, "NO");

    list.keep(&station("c", &[]), &place("x"));
    list.forget("c");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FULL);

    list.keep(&station("a", &[]), &place("x"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("volume: 3"), "renewed, not replaced: {text}");
}

#[test]
fn a_damaged_file_is_set_aside_not_written_over() {
    let (_dir, file) = folder();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "stations: [").unwrap();
    let list = Favourites::open(file.clone());
    list.keep(&station("a", &[]), &place("x"));

    let aside = file.with_extension("yaml.unreadable");
    assert_eq!(std::fs::read_to_string(aside).unwrap(), "stations: [");
    assert_eq!(ids(&Favourites::open(file)), ["a"]);
}
