//! The list of the world's radios in the service, on the demo library.

mod kept;

use std::time::{Duration, Instant, SystemTime};

use klang_player::{
    AirState, RadioDirectory, RadioKind, RadioOrigin, RadioPlace, RadioStation, RadioWire, Status,
};
use klang_wire::{Kind, Page, Property, ToWindow};
use serde_json::Value;

use super::told::value_of;
use crate::core::brought::Brought;
use crate::core::{Arrived, Core, Outcome, Scratch, Update};
use crate::lang::Lang;

const TIMEOUT: Duration = Duration::from_secs(60);
/// A demo station, and what its addresses begin with.
const STATION: &str = "tram-nine";
const HOST: &str = "radio.invalid";
/// Where the demo keeps the list.
const LIST_FILE: &str = "demo/radios-1.yaml";

fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.start();
    (dir, core)
}

fn consenting() -> (tempfile::TempDir, Core) {
    let (dir, mut core) = core();
    core.set_setting("radio-browser", "true").unwrap();
    (dir, core)
}

/// Polls until the load `id` reported: all that was told, and how it ended.
fn ended(core: &mut Core, id: i32) -> (Vec<Update>, Outcome) {
    let start = Instant::now();
    let mut updates = Vec::new();
    loop {
        updates.extend(core.poll());
        let outcome = updates.iter().find_map(|update| match update {
            Update::Loaded {
                id: of, outcome, ..
            } if *of == id => Some(outcome.clone()),
            _ => None,
        });
        if let Some(outcome) = outcome {
            return (updates, outcome);
        }
        assert!(start.elapsed() < TIMEOUT, "load {id} never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn told(updates: &[Update], page: Page) -> Value {
    let property = Property::Page(page);
    let json = updates.iter().find_map(|update| value_of(update, property));
    serde_json::from_str(json.expect("told")).unwrap()
}

fn places(core: &mut Core) -> (Vec<Update>, Value) {
    let id = core.load_places();
    let (updates, outcome) = ended(core, id);
    assert_eq!(outcome, Outcome::Ok);
    let list = told(&updates, Page::Places);
    (updates, list)
}

fn playing(core: &mut Core) -> Status {
    let start = Instant::now();
    loop {
        core.poll();
        let status = core.player.as_ref().unwrap().status();
        let air = status.on_air.as_ref();
        if air.is_some_and(|air| air.state == AirState::Playing) {
            return status;
        }
        assert!(start.elapsed() < TIMEOUT, "never: {status:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

const OLD_LIST: &str = r#"[{"id":"old-ferry","name":"Old Ferry","url":"http://radio.invalid/old-ferry","homepage":"","country":"DE","state":"","at":[53.551,9.993],"tags":"","codec":"MP3","bitrate":128,"clicks":1,"hls":false}]"#;

type Ask = fn(&mut Core) -> i32;

fn no_consent() -> Outcome {
    Outcome::Failed("no-consent".into())
}

#[test]
fn without_the_yes_every_ask_says_no_consent_and_no_trouble() {
    let (dir, mut core) = core();
    let asks: [Ask; 4] = [
        |core| core.find_places("tram"),
        |core| core.load_places(),
        |core| core.load_place("x"),
        |core| core.tune_station(STATION),
    ];
    for ask in asks {
        let id = ask(&mut core);
        let (updates, outcome) = ended(&mut core, id);
        assert_eq!(outcome, no_consent());
        let troubled = updates.iter().any(|u| matches!(u, Update::Trouble(_)));
        assert!(!troubled, "{updates:?}");
    }
    assert!(!dir.path().join(LIST_FILE).exists());
}

#[test]
fn the_yes_taken_back_stops_the_list() {
    let (dir, mut core) = consenting();
    places(&mut core);
    assert!(dir.path().join(LIST_FILE).exists());
    assert!(core.atlas.holds());
    core.set_setting("radio-browser", "false").unwrap();
    assert!(!core.atlas.holds());

    let id = core.tune_station(STATION);
    assert_eq!(ended(&mut core, id).1, no_consent());
}

#[test]
fn the_places_come_with_stable_ids_the_busiest_first() {
    let (_dir, mut core) = consenting();
    let (_, list) = places(&mut core);
    let list = list.as_array().unwrap();
    assert!(!list.is_empty());

    let counts: Vec<u64> = list
        .iter()
        .map(|p| p["stations"].as_u64().unwrap())
        .collect();
    assert!(counts.is_sorted_by(|a, b| a >= b), "{counts:?}");
    assert!(list.iter().any(|p| p["kind"] == "town"));
    assert!(list.iter().any(|p| p["kind"] == "area"));
    for place in list {
        for key in ["id", "name", "country"] {
            assert!(!place[key].as_str().unwrap().is_empty(), "{place}");
        }
        assert!(place["lat"].is_number() && place["lon"].is_number());
    }
    assert_eq!(places(&mut core).1.as_array().unwrap(), list);
}

#[test]
fn a_place_lists_its_stations_without_addresses() {
    let (_dir, mut core) = consenting();
    let (mut updates, list) = places(&mut core);
    let id = list[0]["id"].as_str().unwrap().to_string();

    let load = core.load_place(&id);
    let (more, outcome) = ended(&mut core, load);
    assert_eq!(outcome, Outcome::Ok);
    let place = told(&more, Page::Place);
    assert_eq!(place["id"], id.as_str());
    let station = &place["stations"][0];
    assert_eq!(station["secure"], false);
    assert!(station["tags"].is_array() && station["bitrate"].is_number());
    assert!(!station["codec"].as_str().unwrap().is_empty());

    updates.extend(more);
    for update in updates {
        let line = serde_json::to_string(&ToWindow::Update(update)).unwrap();
        assert!(!line.contains(HOST), "{line}");
    }
}

/// A page asks for a place without having asked for the places.
#[test]
fn a_place_or_station_needs_no_loaded_list() {
    let (_dir, mut core) = consenting();
    let load = core.load_place("nowhere");
    let outcome = ended(&mut core, load).1;
    assert_eq!(outcome, Outcome::Failed("no such place".into()));

    let load = core.tune_station("nowhere");
    let outcome = ended(&mut core, load).1;
    assert_eq!(outcome, Outcome::Failed("no such station".into()));
}

#[test]
fn a_listed_station_plays_and_names_its_place() {
    let (_dir, mut core) = consenting();
    let (_, list) = places(&mut core);

    let load = core.tune_station(STATION);
    let (_, outcome) = ended(&mut core, load);
    assert_eq!(outcome, Outcome::Ok);
    let status = playing(&mut core);
    let air = status.on_air.as_ref().unwrap();
    let RadioOrigin::Listed { place } = &air.origin else {
        panic!("{air:?}");
    };
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == place.as_str())
    );

    let shown = crate::views::status(&status);
    assert_eq!(shown["onAir"]["station"], STATION);
    assert_eq!(shown["onAir"]["placeId"], place.as_str());
    assert!(!shown.to_string().contains(HOST), "{shown}");
}

#[test]
fn a_listed_station_comes_back_in_the_next_klangd() {
    let (_dir, mut core) = consenting();
    let load = core.tune_station(STATION);
    ended(&mut core, load);
    playing(&mut core);

    core.live_again = Some(STATION.into());
    core.leave_live();
    core.stop();
    core.tune_in_again();
    let status = playing(&mut core);
    let air = status.on_air.unwrap();
    assert_eq!(air.id, STATION);
    // As a listed one, so it still reaches only outside.
    assert!(matches!(air.origin, RadioOrigin::Listed { .. }), "{air:?}");
}

/// A week old, the list on disk still names the station: no wait for a new one.
#[test]
fn a_station_comes_back_from_an_old_list_on_disk() {
    let (dir, mut core) = consenting();
    let file = dir.path().join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD_LIST).unwrap();
    let old = SystemTime::now() - Duration::from_secs(8 * 24 * 60 * 60);
    let written = std::fs::File::options().write(true).open(&file).unwrap();
    written.set_modified(old).unwrap();

    core.live_again = Some("old-ferry".into());
    core.tune_in_again();
    let status = playing(&mut core);
    assert_eq!(status.on_air.unwrap().id, "old-ferry");
}

/// The answer of a load asked before the yes was taken back.
fn arrived(core: &mut Core, kind: Kind, brought: Brought) -> Vec<Update> {
    let ticket = core.book.ticket(kind);
    core.take(Arrived::Load(ticket, Ok(brought)))
}

#[test]
fn what_arrives_after_the_yes_is_taken_back_does_nothing() {
    let (_dir, mut core) = core();
    let list = one_station();
    let station = || list.stations[0].clone();
    for (kind, brought) in [
        (Kind::Tune, Brought::tuned_listed(station(), "p".into())),
        (Kind::Tune, Brought::listed_back(station(), "p".into())),
        (Kind::Places, Brought::places(&list, Lang::English)),
        (Kind::Place, Brought::place(&list, &list.places[0])),
    ] {
        let updates = arrived(&mut core, kind, brought);
        let [Update::Loaded { outcome, .. }] = &updates[..] else {
            panic!("{kind:?}: {updates:?}");
        };
        assert_eq!(*outcome, no_consent(), "{kind:?}");
    }
    std::thread::sleep(Duration::from_millis(500));
    core.poll();
    assert_eq!(core.player.as_ref().unwrap().status().on_air, None);
}

fn one_station() -> RadioDirectory {
    let mut directory = RadioDirectory::default();
    directory.places.push(RadioPlace {
        id: "p".into(),
        kind: RadioKind::Town,
        name: "P".into(),
        german: None,
        country: "DE".into(),
        lat: 0.0,
        lon: 0.0,
        stations: vec![0],
    });
    directory.stations.push(RadioStation {
        also: Vec::new(),
        id: "u".into(),
        name: "U".into(),
        url: "http://radio.invalid/u".into(),
        wire: RadioWire::Plain,
        codec: "MP3".into(),
        bitrate: 128,
        tags: String::new(),
        country: "DE".into(),
        popularity: 1,
        place: 0,
    });
    directory
}

#[test]
fn the_kinds_are_places_place_and_tune() {
    let (_dir, mut core) = consenting();
    let asks: [(Ask, Kind); 3] = [
        (|core| core.load_places(), Kind::Places),
        (|core| core.load_place("x"), Kind::Place),
        (|core| core.tune_station(STATION), Kind::Tune),
    ];
    for (ask, kind) in asks {
        let id = ask(&mut core);
        let (updates, _) = ended(&mut core, id);
        let of = updates.iter().find_map(|update| match update {
            Update::Loaded { id: of, kind, .. } if *of == id => Some(*kind),
            _ => None,
        });
        assert_eq!(of, Some(kind));
    }
}

fn found(core: &mut Core, text: &str) -> (Outcome, Option<Value>) {
    let id = core.find_places(text);
    let (updates, outcome) = ended(core, id);
    let property = Property::Page(Page::PlaceHits);
    let json = updates.iter().find_map(|update| value_of(update, property));
    (
        outcome,
        json.map(|json| serde_json::from_str(json).unwrap()),
    )
}

#[test]
fn a_search_brings_places_by_id_and_stations_without_addresses() {
    let (_dir, mut core) = consenting();
    let (_, list) = places(&mut core);

    let (outcome, hits) = found(&mut core, "tram");
    let hits = hits.unwrap();
    assert_eq!(outcome, Outcome::Ok);
    assert_eq!(hits["text"], "tram");
    let station = &hits["stations"][0];
    assert_eq!(station["id"], STATION);
    let known = list.as_array().unwrap().iter().map(|place| &place["id"]);
    assert!(known.into_iter().any(|id| *id == station["placeId"]));
    assert!(!hits.to_string().contains(HOST), "{hits}");

    let town = list[0]["name"].as_str().unwrap().to_string();
    let hits = found(&mut core, &town).1.unwrap();
    let first = hits["places"].as_array().unwrap();
    assert!(first.contains(&list[0]["id"]), "{town}: {hits}");

    let (outcome, hits) = found(&mut core, "zzzz-nothing");
    assert_eq!(outcome, Outcome::Empty);
    assert_eq!(hits.unwrap()["stations"], Value::Array(Vec::new()));
}

/// Long enough for a load of the demo to lie there, not yet taken.
const ARRIVAL: Duration = Duration::from_millis(500);

fn take_back(core: &mut Core) {
    core.set_setting("radio-browser", "false").unwrap();
}

#[test]
fn a_load_that_fails_after_the_yes_is_taken_back_says_no_consent_alone() {
    let (_dir, mut core) = consenting();
    let id = core.tune_station("nowhere");
    std::thread::sleep(ARRIVAL);
    take_back(&mut core);
    let (updates, outcome) = ended(&mut core, id);
    assert_eq!(outcome, no_consent());
    let troubled = updates.iter().any(|u| matches!(u, Update::Trouble(_)));
    assert!(!troubled, "{updates:?}");

    let ticket = core.book.ticket(Kind::Places);
    let failed = Err("Radio Browser did not answer".into());
    let updates = core.take(Arrived::Load(ticket, failed));
    let [Update::Loaded { outcome, .. }] = &updates[..] else {
        panic!("{updates:?}");
    };
    assert_eq!(*outcome, no_consent());
}

#[test]
fn a_yes_given_again_revives_no_old_wish() {
    let (_dir, mut core) = consenting();
    let id = core.tune_station(STATION);
    std::thread::sleep(ARRIVAL);
    take_back(&mut core);
    core.set_setting("radio-browser", "true").unwrap();

    assert_eq!(ended(&mut core, id).1, no_consent());
    std::thread::sleep(ARRIVAL);
    core.poll();
    assert_eq!(core.player.as_ref().unwrap().status().on_air, None);

    // A new wish counts.
    let id = core.tune_station(STATION);
    assert_eq!(ended(&mut core, id).1, Outcome::Ok);
}
