use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use klang_radiobrowser::{Kind, Place, Wire};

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

/// A list of `stations`, all in the town "x".
fn listing(stations: &[Station]) -> Directory {
    let town = Place {
        id: "town/DE/x".into(),
        kind: Kind::Town,
        name: "x".into(),
        german: None,
        country: "DE".into(),
        lat: 0.0,
        lon: 0.0,
        stations: (0..stations.len()).collect(),
    };
    let mut list = Directory::default();
    list.places.push(town);
    list.stations = stations.to_vec();
    list
}

/// Keeps `id`, with the ids `also`, out of a list that has only it.
fn keep(list: &Favourites, id: &str, also: &[&str]) -> Result<(), String> {
    let one = station(id, also);
    list.keep(&one, &listing(std::slice::from_ref(&one)))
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
    keep(&list, "a", &[]).unwrap();
    keep(&list, "b", &[]).unwrap();

    let back = Favourites::open(file.clone());
    assert_eq!(ids(&back), ["b", "a"]);
    let first = &back.kept()[0];
    assert_eq!(
        (first.name.as_str(), first.place_id.as_str()),
        ("Radio b", "town/DE/x")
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
    keep(&list, "a", &[]).unwrap();
    keep(&list, "b", &[]).unwrap();
    keep(&list, "a", &[]).unwrap();
    assert_eq!(ids(&list), ["b", "a"], "where it was");
    list.forget("a", None).unwrap();
    list.forget("never-kept", None).unwrap();
    assert_eq!(ids(&Favourites::open(file)), ["b"]);
}

/// Kept again as the station leads with another id: one entry, under the one kept first.
#[test]
fn another_id_of_the_station_is_the_same_entry() {
    let (_dir, file) = folder();
    let list = Favourites::open(file);
    keep(&list, "old", &[]).unwrap();
    keep(&list, "new", &["old"]).unwrap();
    assert_eq!(ids(&list), ["old"]);
    assert_eq!(others(&list), [vec!["new"]]);
}

#[test]
fn what_klang_does_not_know_stays_in_the_file() {
    let (_dir, file) = folder();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, FULL).unwrap();
    let list = Favourites::open(file.clone());
    assert_eq!(ids(&list), ["a", "b"], "the folder is not a station");
    assert_eq!(list.kept()[1].country, "NO");

    keep(&list, "c", &[]).unwrap();
    list.forget("c", None).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FULL);

    keep(&list, "a", &[]).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("volume: 3"), "renewed, not replaced: {text}");
}

#[test]
fn a_damaged_file_is_set_aside_not_written_over() {
    let (_dir, file) = folder();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "stations: [").unwrap();
    let list = Favourites::open(file.clone());
    keep(&list, "a", &[]).unwrap();

    let aside = file.with_extension("yaml.unreadable");
    assert_eq!(std::fs::read_to_string(aside).unwrap(), "stations: [");
    assert_eq!(ids(&Favourites::open(file)), ["a"]);
}

fn written(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A tag (how a later klang may write a choice with a value) and a version of another shape.
#[test]
fn tags_and_any_version_are_read_and_stay() {
    for version in ["'2'", "1.1", "", "9999999999"] {
        let (_dir, file) = folder();
        let text = format!(
            "version: {version}\nstations:\n- !new {{id: b}}\n- id: a\n  name: A\n  \
             place-id: p\n  place: P\n  shape: !x 1\nextra: !x [1]\n"
        );
        written(&file, &text);
        let list = Favourites::open(file.clone());
        assert_eq!(ids(&list), ["a"], "version {version:?}");

        keep(&list, "c", &[]).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        for stays in ["!new", "shape: !x 1", "extra: !x"] {
            assert!(after.contains(stays), "{stays} lost: {after}");
        }
    }
}

#[test]
fn a_change_from_outside_is_not_written_over() {
    let (_dir, file) = folder();
    let list = Favourites::open(file.clone());
    keep(&list, "a", &[]).unwrap();
    keep(&Favourites::open(file.clone()), "b", &[]).unwrap();
    keep(&list, "c", &[]).unwrap();
    assert_eq!(ids(&list), ["c", "b", "a"]);
}

/// As dotfiles are laid out.
#[test]
fn a_link_stays_a_link() {
    let (dir, file) = folder();
    let target = dir.path().join("dotfiles.yaml");
    written(&file, "");
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&target, "version: 1\nstations: []\n").unwrap();
    std::os::unix::fs::symlink(&target, &file).unwrap();

    keep(&Favourites::open(file.clone()), "a", &[]).unwrap();
    assert!(file.symlink_metadata().unwrap().is_symlink());
    let text = std::fs::read_to_string(target).unwrap();
    assert!(text.contains("Radio a"), "{text}");
}

#[test]
fn what_cannot_be_written_is_not_kept() {
    let (_dir, file) = folder();
    let folder = file.parent().unwrap();
    std::fs::create_dir_all(folder).unwrap();
    std::fs::set_permissions(folder, PermissionsExt::from_mode(0o500)).unwrap();
    let list = Favourites::open(file.clone());
    assert!(keep(&list, "a", &[]).is_err());
    let shown = ids(&list);
    std::fs::set_permissions(folder, PermissionsExt::from_mode(0o700)).unwrap();
    assert_eq!(shown, Vec::<String>::new());
}

fn others(list: &Favourites) -> Vec<Vec<String>> {
    let ids = |kept: KeptStation| kept.ids().skip(1).map(str::to_string).collect();
    list.kept().into_iter().map(ids).collect()
}

/// Radio Browser drops the entry it was kept under: another of its ids finds it.
#[test]
fn the_other_ids_are_kept_and_brought_up_at_the_next_write() {
    let (_dir, file) = folder();
    let list = Favourites::open(file.clone());
    keep(&list, "a", &["b"]).unwrap();
    assert_eq!(others(&list), [vec!["b"]]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("other-ids:"), "{text}");

    // Now "b" leads, "c" came, "a" is gone, and it has another name.
    let mut now = station("b", &["c"]);
    now.name = "Renamed".into();
    let added = station("z", &[]);
    list.keep(&added, &listing(&[now, added.clone()])).unwrap();
    assert_eq!(ids(&list), ["z", "a"]);
    assert_eq!(list.kept()[1].name, "Renamed");
    assert_eq!(others(&list)[1], ["b", "c"]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("other-ids:").count(), 1, "none for z: {text}");

    list.forget("a", None).unwrap();
    assert_eq!(ids(&list), ["z"], "dropped by any of its ids");
}

#[test]
fn the_other_ids_have_a_bound() {
    let (_dir, file) = folder();
    let list = Favourites::open(file);
    let many: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    keep(&list, "a", &many).unwrap();
    assert_eq!(others(&list)[0].len(), MOST_OTHER_IDS);
}

/// Kept apart, one station in the list since: the file keeps both, a drop takes both.
#[test]
fn two_entries_of_one_station_stay_two_in_the_file() {
    let (_dir, file) = folder();
    let list = Favourites::open(file);
    keep(&list, "a", &[]).unwrap();
    keep(&list, "b", &[]).unwrap();
    let one = listing(&[station("b", &["a"]), station("c", &[])]);

    list.keep(&one.stations[1], &one).unwrap();
    assert_eq!(ids(&list), ["c", "b", "a"]);
    list.keep(&one.stations[0], &one).unwrap();
    assert_eq!(ids(&list), ["c", "b", "a"], "it is kept already");

    list.forget("a", Some(&one)).unwrap();
    assert_eq!(ids(&list), ["c"]);
}

/// Only the value klang reads is compared: the rest of a field stays as it is.
#[test]
fn what_is_unknown_in_a_known_field_stays() {
    let (_dir, file) = folder();
    written(
        &file,
        "version: 1\nstations:\n- id: a\n  other-ids: [d, {id: e, seen: 5}]\n  \
         name: !x Radio a\n  place-id: town/DE/x\n  place: x\n  place-german: {later: 1}\n  \
         country: !y DE\n",
    );
    let list = Favourites::open(file.clone());
    keep(&list, "a", &["f"]).unwrap();

    let text = std::fs::read_to_string(&file).unwrap();
    for stays in ["seen: 5", "!x Radio a", "later: 1", "!y DE", "- f"] {
        assert!(text.contains(stays), "{stays} lost: {text}");
    }
}

#[test]
fn a_link_that_leads_nowhere_is_not_replaced() {
    let (dir, file) = folder();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(dir.path().join("away/there.yaml"), &file).unwrap();

    assert!(keep(&Favourites::open(file.clone()), "a", &[]).is_err());
    assert!(file.symlink_metadata().unwrap().is_symlink());
}

/// The limit the documentation names.
#[test]
fn what_cannot_be_read_at_all_is_set_aside() {
    let (_dir, file) = folder();
    written(
        &file,
        "stations: []\nbig: 99999999999999999999999999999999999999999\nbig: 1\n",
    );
    assert_eq!(ids(&Favourites::open(file.clone())), Vec::<String>::new());
    assert!(file.with_extension("yaml.unreadable").exists());
}
