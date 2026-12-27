//! The stations as the window asks for them: the list, tuning, and what the status names.

use std::time::{Duration, Instant};

use klang_player::{KeyStore, Station};
use klang_wire::{Found, Live, Page, Property};
use serde_json::Value;

use super::super::{Core, Kind, Origin, Outcome, Update};

/// A core with the demo's player open.
fn demo_core(name: &str) -> (Core, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("klang-station-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.connect();
    (core, dir)
}

/// Polls until `found` picks something out of an update (or the time is up).
fn until<T>(core: &mut Core, mut found: impl FnMut(&Update) -> Option<T>) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < super::super::tests::MUSIC_IN {
        if let Some(hit) = core.poll().iter().find_map(&mut found) {
            return Some(hit);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn set_to(update: &Update, wanted: Property) -> Option<Value> {
    match update {
        Update::Set { property, value } if *property == wanted => {
            serde_json::from_str(value.text()).ok()
        }
        _ => None,
    }
}

fn outcome(update: &Update, wanted: Kind) -> Option<Outcome> {
    match update {
        Update::Loaded { kind, outcome, .. } if *kind == wanted => Some(outcome.clone()),
        _ => None,
    }
}

#[test]
fn the_stations_come_with_their_group() {
    let (mut core, dir) = demo_core("list");

    core.load_stations();
    let listed = until(&mut core, |update| {
        set_to(update, Property::Page(Page::Stations))
    });
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    let listed = listed.expect("no stations told");
    let of = |id: &str| {
        let all = listed.as_array().expect("a list");
        all.iter().find(|one| one["id"] == id).cloned()
    };
    assert_eq!(of("mixed").expect("mixed")["kind"], "mix");
    assert_eq!(of("decade:1980").expect("80s")["kind"], "decade");
    assert_eq!(of("decade:1980").expect("80s")["songs"], 15);
    assert_eq!(of("mood:calm").expect("calm")["kind"], "mood");
    assert_eq!(of("mood:calm").expect("calm")["songs"], Value::Null);
}

#[test]
fn a_tuned_station_is_named_in_the_status() {
    let (mut core, dir) = demo_core("tune");

    core.tune("decade:1980");
    let report = until(&mut core, |update| outcome(update, Kind::Tune));
    let status = report.as_ref().and_then(|_| {
        until(&mut core, |update| {
            set_to(update, Property::Player(Live::Status))
                .filter(|status| !status["song"].is_null())
        })
    });
    core.play_list(&[], 0.0, super::super::After::Stop);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(report, Some(Outcome::Ok));
    let status = status.expect("nothing plays");
    assert_eq!(status["station"], "decade:1980");
    let year = status["song"]["year"].as_u64().expect("a year");
    assert!((1980..1990).contains(&year), "{year}");
}

#[test]
fn a_station_that_is_none_fails() {
    let (mut core, dir) = demo_core("none");

    core.tune("off");
    let report = until(&mut core, |update| outcome(update, Kind::Tune));
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(report, Some(Outcome::Failed("no such station".into())));
}

/// A station may load for seconds: music chosen meanwhile stays.
#[test]
fn a_late_station_leaves_other_music_alone() {
    let (mut core, dir) = demo_core("late");
    core.load_catalog(5);
    let songs = until(&mut core, |update| {
        set_to(update, Property::Library(Found::Catalog))
    });
    let songs = songs.expect("no catalog");
    let id = songs[0]["id"].as_str().expect("an id").to_string();

    core.tune("decade:1980");
    core.play_from(&[id], 0, super::super::After::Stop);
    let tuned = until(&mut core, |update| outcome(update, Kind::Tune));

    core.radio(klang_wire::What::Album, "none");
    core.tune("decade:1980");
    let radio = until(&mut core, |update| outcome(update, Kind::Radio));
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(tuned, Some(Outcome::Replaced));
    assert_eq!(radio, Some(Outcome::Replaced), "a station after a radio");
}

/// A mode opened while a station loads keeps its music.
#[test]
fn a_late_station_leaves_a_mode_alone() {
    let (mut core, dir) = demo_core("mode");
    core.load_catalog(5);
    let songs = until(&mut core, |update| {
        set_to(update, Property::Library(Found::Catalog))
    });
    let part = serde_json::json!({ "id": songs.expect("no catalog")[0]["id"] });

    core.tune("decade:1980");
    core.scene(&[part], 0.0);
    let under_scene = until(&mut core, |update| outcome(update, Kind::Tune));
    core.tune("decade:1980");
    core.ambience("wetter", 0.0);
    let under_ambience = until(&mut core, |update| outcome(update, Kind::Tune));
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(under_scene, Some(Outcome::Replaced), "a scene");
    assert_eq!(under_ambience, Some(Outcome::Replaced), "an ambience");
}

/// Back on the station that plays: the one still loading does not come, the song goes on.
#[test]
fn turning_back_keeps_the_station_that_plays() {
    let (mut core, dir) = demo_core("back");
    let playing = |core: &mut Core| {
        until(core, |update| {
            set_to(update, Property::Player(Live::Status)).filter(|now| !now["song"].is_null())
        })
    };
    core.tune("decade:1980");
    let before = playing(&mut core).expect("nothing plays");

    let late = core.tune("mixed");
    let back = core.tune("decade:1980");
    let mut ends = Vec::new();
    until(&mut core, |update| {
        if let Update::Loaded { id, outcome, .. } = update {
            ends.push((*id, outcome.clone()));
        }
        (ends.len() == 2).then_some(())
    });
    // Time for a put on to be heard.
    std::thread::sleep(Duration::from_millis(500));
    let after = core.player.as_ref().expect("a player").status();
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);

    ends.sort_by_key(|(id, _)| *id);
    assert_eq!(ends, [(late, Outcome::Replaced), (back, Outcome::Ok)]);
    assert_eq!(after.station, Station::parse("decade:1980"));
    assert_eq!(after.song.expect("a song").id, before["song"]["id"]);
}
