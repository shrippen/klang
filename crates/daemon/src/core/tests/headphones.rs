//! OPRA's profiles in the service, on the demo library.

use std::time::{Duration, Instant};

use klang_wire::{Page, Property};
use serde_json::Value;

use super::told::value_of;
use crate::core::{Core, Outcome, Scratch, Update};

const TIMEOUT: Duration = Duration::from_secs(60);
/// Where the demo keeps the list.
const LIST_FILE: &str = "demo/headphones-1.yaml";
/// Long enough for a load of the demo to lie there, not yet taken.
const ARRIVAL: Duration = Duration::from_millis(500);

fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.start();
    (dir, core)
}

fn consenting() -> (tempfile::TempDir, Core) {
    let (dir, mut core) = core();
    core.set_setting("opra", "true").unwrap();
    (dir, core)
}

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

fn found(updates: &[Update]) -> Option<Value> {
    let property = Property::Page(Page::Headphones);
    let json = updates.iter().find_map(|update| value_of(update, property));
    json.map(|json| serde_json::from_str(json).unwrap())
}

fn no_consent() -> Outcome {
    Outcome::Failed("no-consent".into())
}

#[test]
fn without_the_yes_a_search_says_no_consent_and_loads_nothing() {
    let (dir, mut core) = core();
    let id = core.find_headphones("studio");
    let (updates, outcome) = ended(&mut core, id);

    assert_eq!(outcome, no_consent());
    assert_eq!(found(&updates), None);
    assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));
    assert!(!dir.path().join(LIST_FILE).exists());
}

#[test]
fn a_search_brings_vendor_model_and_profiles() {
    let (dir, mut core) = consenting();
    let id = core.find_headphones("studio 400");
    let (updates, outcome) = ended(&mut core, id);
    assert_eq!(outcome, Outcome::Ok);
    assert!(dir.path().join(LIST_FILE).exists());

    let found = found(&updates).unwrap();
    assert_eq!(found["text"], "studio 400");
    let hit = &found["hits"][0];
    assert_eq!(hit["vendor"], "Example Audio");
    assert_eq!(hit["model"], "Studio 400");
    let profile = &hit["profiles"][0];
    assert_eq!(profile["author"], "Anna Muster");
    assert_eq!(profile["details"], "Measured by Lab A • Example Target");
    assert_eq!(profile["preamp"], -4.5);
    assert_eq!(profile["bands"][0]["kind"], "low-shelf");
    assert_eq!(profile["bands"][0]["gain-db"], 4.0);
    assert_eq!(profile["cut"], 0);
    assert_eq!(profile["unknown"], Value::Array(Vec::new()));

    for nothing in ["zzzz", ""] {
        let id = core.find_headphones(nothing);
        assert_eq!(ended(&mut core, id).1, Outcome::Empty, "{nothing:?}");
    }
}

#[test]
fn the_no_removes_the_list_and_what_is_on_its_way() {
    let (dir, mut core) = consenting();
    let id = core.find_headphones("studio");
    ended(&mut core, id);

    let id = core.find_headphones("studio");
    std::thread::sleep(ARRIVAL);
    core.set_setting("opra", "false").unwrap();
    let (updates, outcome) = ended(&mut core, id);

    assert_eq!(outcome, no_consent());
    assert_eq!(found(&updates), None);
    assert!(!dir.path().join(LIST_FILE).exists());
}

/// A list left by an earlier run goes, when the yes is not in the settings.
#[test]
fn a_list_without_the_yes_is_removed_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(LIST_FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "[]").unwrap();

    let mut core = Core::scratch(dir.path(), Scratch::Demo);
    core.start();

    assert!(!file.exists());
}

fn changes(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    pairs.iter().map(owned).collect()
}

/// The name of the profile stays until bands or preamp of the curve are changed by hand.
#[test]
fn a_change_by_hand_takes_the_profile_s_name_away() {
    let (_dir, mut core) = core();
    // One sound for all: no output that opens meanwhile takes the change elsewhere.
    core.set_setting("eq-per-device", "false").unwrap();
    let device = None;
    let curve = r#"{"name":"Example · Anna","enabled":true,"preamp-db":-4.0,
        "bands":[{"kind":"peak","hz":100.0,"gain-db":2.0,"q":1.0}]}"#;
    let apply = changes(&[("dsp.headphone-curve", curve)]);
    let kept = |core: &Core| core.settings.get().dsp;

    core.change_sound(device, &apply);
    assert_eq!(kept(&core).headphone_curve.name, "Example · Anna");
    // The equalizer is the person's own: nothing there is the profile's.
    assert!(!kept(&core).eq.enabled);
    assert_eq!(kept(&core).preamp_db, 0.0);
    // What is not the profile's.
    core.change_sound(
        device,
        &changes(&[("dsp.headphone-curve.enabled", "false")]),
    );
    core.change_sound(device, &changes(&[("dsp.preamp-db", "-3.0")]));
    assert_eq!(kept(&core).headphone_curve.name, "Example · Anna");

    core.change_sound(
        device,
        &changes(&[("dsp.headphone-curve.preamp-db", "-3.0")]),
    );
    assert_eq!(kept(&core).headphone_curve.name, "");

    core.change_sound(device, &apply);
    core.set_setting("dsp.headphone-curve.bands", "[]").unwrap();
    assert_eq!(kept(&core).headphone_curve.name, "");
}

/// No Navidrome is needed: the player is open, the list is OPRA's. A young list is kept
/// beforehand, so nothing is asked of OPRA.
#[test]
fn a_search_needs_no_navidrome() {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("cache/headphones-1.yaml");
    std::fs::create_dir_all(list.parent().unwrap()).unwrap();
    let kept = r#"[{"id":"a","vendor":"Example Audio","model":"Studio 400","profiles":[]}]"#;
    std::fs::write(&list, kept).unwrap();
    std::fs::write(dir.path().join("settings.yaml"), "opra: true\n").unwrap();
    let mut core = Core::scratch(dir.path(), Scratch::Servers);
    core.start();

    // Once while the servers are still asked, once after.
    for when in ["while checking", "after the check"] {
        let id = core.find_headphones("studio");
        let (updates, outcome) = ended(&mut core, id);
        assert_eq!(outcome, Outcome::Ok, "{when}");
        assert_eq!(found(&updates).unwrap()["hits"][0]["model"], "Studio 400");
    }
}
