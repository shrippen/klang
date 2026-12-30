//! The stations kept, in the service, on the demo library.

use std::time::{Duration, SystemTime};

use serde_json::Value;

use klang_player::RadioAge;

use super::{LIST_FILE, STATION, consenting, ended, places, playing, told};
use crate::core::places::MOST_TYPED;
use crate::core::{Core, Outcome, Update};
use klang_wire::Page;

/// The stations kept as the window would be told now.
fn shown(core: &Core) -> Vec<Value> {
    let json = told(&[core.told_kept()], Page::Kept);
    json.as_array().unwrap().clone()
}

fn loaded(core: &mut Core) -> (Vec<Update>, Vec<Value>) {
    let load = core.load_kept();
    let (updates, outcome) = ended(core, load);
    assert!(
        matches!(outcome, Outcome::Ok | Outcome::Empty),
        "{outcome:?}"
    );
    let rows = told(&updates, Page::Kept);
    (updates, rows.as_array().unwrap().clone())
}

/// A list of one station in two entries: "b-new" is the one played.
const TWICE: &str = r#"[{"id":"a-old","name":"Hafenfunk","url":"http://radio.invalid/hafen","homepage":"","country":"DE","state":"","at":[53.551,9.993],"tags":"","codec":"MP3","bitrate":128,"clicks":1,"hls":false},{"id":"b-new","name":"Hafenfunk","url":"http://radio.invalid/hafen","homepage":"","country":"DE","state":"","at":[53.551,9.993],"tags":"","codec":"MP3","bitrate":128,"clicks":9,"hls":false}]"#;

#[test]
fn a_kept_station_is_told_with_its_place_and_without_an_address() {
    let (_dir, mut core) = consenting();
    let (_, list) = places(&mut core);

    core.keep_station(STATION).unwrap();
    let rows = shown(&core);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!(
        (&row["id"], &row["kept"]),
        (&STATION.into(), &STATION.into())
    );
    assert_eq!(row["gone"], false);
    assert_eq!(row["country"].as_str().map(str::len), Some(2), "{row}");
    let at = |p: &Value| p["id"] == row["placeId"];
    assert!(list.as_array().unwrap().iter().any(at), "{row}");
    assert!(!row.to_string().contains("radio.invalid"), "{row}");

    core.drop_station(STATION).unwrap();
    assert_eq!(shown(&core), Vec::<Value>::new());
}

#[test]
fn without_the_yes_they_show_and_no_list_is_read() {
    let (dir, mut core) = consenting();
    places(&mut core);
    core.keep_station(STATION).unwrap();
    core.set_setting("radio-browser", "false").unwrap();
    std::fs::remove_file(dir.path().join(LIST_FILE)).unwrap();

    let (updates, rows) = loaded(&mut core);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["gone"], false);
    assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));
    assert!(
        !dir.path().join(LIST_FILE).exists(),
        "asked without the yes"
    );
    assert!(!core.atlas.holds());

    core.drop_station(STATION).unwrap();
    assert_eq!(shown(&core), Vec::<Value>::new());
}

#[test]
fn nothing_kept_reads_no_list() {
    let (dir, mut core) = consenting();
    let (_, rows) = loaded(&mut core);
    assert_eq!(rows, Vec::<Value>::new());
    assert!(!dir.path().join(LIST_FILE).exists());
}

#[test]
fn a_station_the_list_no_longer_has_is_gone() {
    let (dir, mut core) = consenting();
    places(&mut core);
    core.keep_station(STATION).unwrap();
    std::fs::write(dir.path().join(LIST_FILE), TWICE).unwrap();
    core.atlas.forget();

    let (_, rows) = loaded(&mut core);
    assert_eq!(rows[0]["gone"], true, "{rows:?}");
    assert_eq!(rows[0]["id"], STATION);
}

#[test]
fn kept_under_another_of_its_ids_it_is_found_and_plays() {
    let (dir, mut core) = consenting();
    let file = dir.path().join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, TWICE).unwrap();
    std::fs::write(
        file.with_file_name("stations.yaml"),
        "stations: [{id: a-old, name: Hafenfunk, place-id: gone, place: Nordhafen}]",
    )
    .unwrap();

    let (_, rows) = loaded(&mut core);
    let row = &rows[0];
    assert_eq!(
        (&row["id"], &row["kept"]),
        (&"b-new".into(), &"a-old".into())
    );
    assert_eq!(row["gone"], false);

    // As the klangd after a restart asks for what played.
    let load = core.tune_station("a-old");
    assert_eq!(ended(&mut core, load).1, Outcome::Ok);
    assert_eq!(playing(&mut core).on_air.unwrap().id, "b-new");
}

/// Two entries kept of one station are one row, which names both: sorting moves both.
#[test]
fn a_row_names_the_other_entries_kept_of_its_station() {
    let (dir, mut core) = consenting();
    let file = dir.path().join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, TWICE).unwrap();
    std::fs::write(
        file.with_file_name("stations.yaml"),
        "stations: [{id: a-old, name: Hafenfunk, place-id: gone, place: N}, \
         {id: b-new, name: Hafenfunk, place-id: gone, place: N}]",
    )
    .unwrap();

    let (_, rows) = loaded(&mut core);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    let mut all = vec![row["kept"].as_str().unwrap()];
    all.extend(
        row["also"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    );
    all.sort_unstable();
    assert_eq!(all, ["a-old", "b-new"]);
}

/// The list on disk, `days` old.
fn aged(file: &std::path::Path, days: u64) {
    let then = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    let list = std::fs::File::options().append(true).open(file).unwrap();
    list.set_modified(then).unwrap();
}

/// Told the kept ones from the old list, a search still wants a current one.
#[test]
fn the_look_up_does_not_hide_that_the_list_is_old() {
    let (dir, mut core) = consenting();
    let file = dir.path().join(LIST_FILE);
    places(&mut core);
    core.keep_station(STATION).unwrap();
    core.atlas.forget();
    aged(&file, 60);

    loaded(&mut core);
    let load = core.find_places("tram");
    ended(&mut core, load);

    let at = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert!(
        at.elapsed().unwrap() < Duration::from_secs(60),
        "not renewed"
    );
}

#[test]
fn without_a_list_on_disk_none_is_asked_for() {
    let (dir, mut core) = consenting();
    places(&mut core);
    core.keep_station(STATION).unwrap();
    core.atlas.forget();
    std::fs::remove_file(dir.path().join(LIST_FILE)).unwrap();

    let (_, rows) = loaded(&mut core);
    assert_eq!(rows[0]["gone"], false);
    assert!(!dir.path().join(LIST_FILE).exists(), "asked for");
}

/// Kept apart, one station in the list: one row, gone with one drop; kept by any id.
#[test]
fn two_entries_of_one_station_are_one_row() {
    let (dir, mut core) = consenting();
    let file = dir.path().join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, TWICE).unwrap();
    let entry = |id| format!("{{id: {id}, name: H, place-id: p, place: P}}");
    std::fs::write(
        file.with_file_name("stations.yaml"),
        format!("stations: [{}, {}]", entry("a-old"), entry("b-new")),
    )
    .unwrap();

    let (_, rows) = loaded(&mut core);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["ids"], serde_json::json!(["b-new", "a-old"]));
    core.drop_station("a-old").unwrap();
    assert_eq!(shown(&core), Vec::<Value>::new());

    core.keep_station("a-old").unwrap();
    assert_eq!(shown(&core)[0]["id"], "b-new");
}

/// Entries of one station: name, land and page alike, `clicks` and `bitrate` as given.
fn list(entries: &[(&str, u32, u32)]) -> String {
    let entry = |&(id, clicks, bitrate): &(&str, u32, u32)| {
        format!(
            r#"{{"id":"{id}","name":"Hafenfunk","url":"https://{id}.invalid/s","homepage":"https://hafen.invalid","country":"DE","state":"","at":[53.551,9.993],"tags":"","codec":"MP3","bitrate":{bitrate},"clicks":{clicks},"hls":false}}"#
        )
    };
    let entries: Vec<String> = entries.iter().map(entry).collect();
    format!("[{}]", entries.join(","))
}

/// What a tune to `id` plays.
fn address(core: &Core, id: &str) -> String {
    let library = core.library().unwrap();
    let found = core
        .atlas
        .station(&library, &core.settings, RadioAge::Current, id);
    found.ok().expect("listed").0.url
}

fn put_list(dir: &std::path::Path, text: &str) {
    let file = dir.join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, text).unwrap();
}

#[test]
fn a_foreign_entry_plays_neither_for_a_kept_station_nor_for_another() {
    let (dir, mut core) = consenting();
    put_list(
        dir.path(),
        &list(&[("real", 50_000, 192), ("foreign", 0, 320)]),
    );
    places(&mut core);
    assert_eq!(address(&core, "real"), "https://real.invalid/s");
    core.keep_station("real").unwrap();
    assert_eq!(address(&core, "real"), "https://real.invalid/s");
}

/// However often another entry is played: the kept one plays its own while the list has it.
#[test]
fn a_kept_station_plays_its_own_entry() {
    let (dir, mut core) = consenting();
    put_list(dir.path(), &list(&[("real", 50, 192)]));
    places(&mut core);
    core.keep_station("real").unwrap();

    put_list(dir.path(), &list(&[("real", 50, 192), ("other", 900, 320)]));
    core.atlas.forget();
    places(&mut core);
    assert_eq!(address(&core, "other"), "https://real.invalid/s");
    core.keep_station("other").unwrap();
    assert_eq!(shown(&core)[0]["kept"], "real", "its own id stays first");

    put_list(dir.path(), &list(&[("other", 900, 320)]));
    core.atlas.forget();
    places(&mut core);
    assert_eq!(address(&core, "real"), "https://other.invalid/s");
}

/// The window takes 100 characters; the service no more.
#[test]
fn a_search_text_has_a_longest_length() {
    let (_dir, mut core) = consenting();
    let hits = |core: &mut Core, text: &str| {
        let load = core.find_places(text);
        let (updates, _) = ended(core, load);
        let hits = told(&updates, Page::PlaceHits);
        hits["stations"].as_array().unwrap().len()
    };
    let long = format!("tram{}nowhere", " ".repeat(MOST_TYPED));
    assert!(hits(&mut core, "tram") > 0);
    assert!(hits(&mut core, &long) > 0, "read beyond the longest");
}

/// An entry of the list: its name, the host of its address, its page and its plays.
fn said(id: &str, name: &str, host: &str, page: &str, clicks: u32) -> String {
    format!(
        r#"{{"id":"{id}","name":"{name}","url":"https://{host}.invalid/s","homepage":"https://{page}.invalid","country":"DE","state":"","at":[53.551,9.993],"tags":"","codec":"MP3","bitrate":128,"clicks":{clicks},"hls":false}}"#
    )
}

/// The list renewed to `entries`, as the window finds it next.
fn renewed(dir: &std::path::Path, core: &mut Core, entries: &[String]) {
    put_list(dir, &format!("[{}]", entries.join(",")));
    core.atlas.forget();
    places(core);
}

fn kept_ids(core: &Core) -> Vec<String> {
    let library = core.library().unwrap();
    let kept = library.kept_stations().into_iter();
    kept.map(|kept| kept.id).collect()
}

/// "twin" was one station with "real" once. Now it is another, and comes first.
#[test]
fn an_entry_that_left_does_not_take_the_kept_station_along() {
    let (dir, mut core) = consenting();
    let real = said("real", "Hafenfunk", "real", "hafen", 50_000);
    let twin = said("twin", "Hafenfunk", "twin", "hafen", 0);
    renewed(dir.path(), &mut core, &[real.clone(), twin]);
    core.keep_station("real").unwrap();

    let away = said("twin", "Andere Welle", "twin", "andere", 0);
    renewed(dir.path(), &mut core, &[away, real]);
    let rows = shown(&core);
    assert_eq!(
        (&rows[0]["id"], &rows[0]["name"]),
        (&"real".into(), &"Hafenfunk".into())
    );
    assert_eq!(
        rows[0]["ids"],
        serde_json::json!(["real"]),
        "no star on twin"
    );
    assert_eq!(address(&core, "real"), "https://real.invalid/s");
    assert_eq!(address(&core, "twin"), "https://twin.invalid/s");

    core.keep_station("twin").unwrap();
    assert_eq!(kept_ids(&core), ["twin", "real"]);
    assert_eq!(shown(&core).len(), 2);
    core.drop_station("twin").unwrap();
    assert_eq!(kept_ids(&core), ["real"]);
}

/// "bridge" has the address of "one" and the page of "two": for a while they are one.
#[test]
fn a_station_merged_for_a_while_loses_no_entry() {
    let (dir, mut core) = consenting();
    let one = said("one", "Radio Eins", "one", "eins", 500);
    let two = said("two", "Radio Eins", "two", "zwei", 400);
    let z = said("z", "Zett", "z", "zett", 1);
    let bridge = said("bridge", "Radio Eins", "one", "zwei", 0);
    let apart = [one.clone(), two.clone(), z.clone()];
    renewed(dir.path(), &mut core, &apart);
    core.keep_station("one").unwrap();
    core.keep_station("two").unwrap();

    renewed(dir.path(), &mut core, &[one, two, z, bridge]);
    core.keep_station("z").unwrap();
    assert_eq!(kept_ids(&core), ["z", "two", "one"]);
    assert_eq!(shown(&core).len(), 2, "one row for the merged one");

    renewed(dir.path(), &mut core, &apart);
    let rows = shown(&core);
    let ids: Vec<&Value> = rows.iter().map(|row| &row["id"]).collect();
    assert_eq!(ids, ["z", "two", "one"]);
    assert_eq!(address(&core, "two"), "https://two.invalid/s");

    core.drop_station("one").unwrap();
    assert_eq!(kept_ids(&core), ["z", "two"]);
}

/// "one" left the list, its other entry "x" is there. "two", kept later, was merged with it
/// once and knows its id too: a tap on the row of "one" is for "x".
#[test]
fn a_row_plays_what_it_shows() {
    let (dir, mut core) = consenting();
    let one = said("one", "Radio Eins", "one", "eins", 500);
    let x = said("x", "Radio Eins", "x", "eins", 100);
    let two = said("two", "Radio Eins", "two", "zwei", 400);
    let z = said("z", "Zett", "z", "zett", 1);
    let bridge = said("bridge", "Radio Eins", "one", "zwei", 0);
    let apart = [one.clone(), x.clone(), two.clone(), z.clone()];
    renewed(dir.path(), &mut core, &apart);
    core.keep_station("one").unwrap();
    core.keep_station("two").unwrap();
    let merged = [one, x.clone(), two.clone(), z.clone(), bridge];
    renewed(dir.path(), &mut core, &merged);
    core.keep_station("z").unwrap();

    renewed(dir.path(), &mut core, &[x, two, z]);
    assert_eq!(address(&core, "one"), "https://x.invalid/s");
    assert_eq!(address(&core, "two"), "https://two.invalid/s");
}

/// "twin" leads the station "real" was kept of: a restart still asks for "real".
#[test]
fn the_note_for_the_next_klangd_names_the_kept_id() {
    let (dir, mut core) = consenting();
    // The demo plays only its own made-up host.
    let real = said("real", "Hafenfunk", "real", "hafen", 400)
        .replace("https://real.invalid/s", "http://radio.invalid/real");
    renewed(dir.path(), &mut core, std::slice::from_ref(&real));
    core.keep_station("real").unwrap();
    let twin = said("twin", "Hafenfunk", "twin", "hafen", 500);
    renewed(dir.path(), &mut core, &[real, twin]);

    let load = core.tune_station("real");
    assert_eq!(ended(&mut core, load).1, Outcome::Ok);
    assert_eq!(playing(&mut core).on_air.unwrap().id, "twin");
    assert_eq!(core.note().unwrap().on_air.as_deref(), Some("real"));
}
