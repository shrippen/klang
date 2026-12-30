//! The stations kept, in the service, on the demo library.

use serde_json::Value;

use super::{LIST_FILE, STATION, consenting, ended, places, playing, told};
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

    core.keep_station(STATION);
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

    core.drop_station(STATION);
    assert_eq!(shown(&core), Vec::<Value>::new());
}

#[test]
fn without_the_yes_they_show_and_no_list_is_read() {
    let (dir, mut core) = consenting();
    places(&mut core);
    core.keep_station(STATION);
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

    core.drop_station(STATION);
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
    core.keep_station(STATION);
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
