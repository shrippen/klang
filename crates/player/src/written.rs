//! The names in the files klang writes: English, small letters, digits and dashes, and one
//! word for one thing. People edit these files, and from 0.1 on the names stay.

use serde::Serialize;
use serde_json::json;
use serde_norway::Value;

use klang_navidrome::{Contributor, Movement, Person, ReplayGain, Song};

use crate::core::{Guest, Kept, Unsent};
use crate::history::Listen;
use crate::later::Noted;
use crate::secrets::KeyStore;
use crate::serverqueue::State;
use crate::settings::{DjMode, Settings};

/// Maps whose keys are the person's: the devices by their own names.
const OWN_KEYS: [&str; 1] = ["devices"];

fn fits(word: &str) -> bool {
    word.chars()
        .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

/// Every key, tag and word of `value` that breaks the rule.
fn odd(value: &Value, found: &mut Vec<String>) {
    let mut check = |word: &str| {
        if !fits(word) {
            found.push(word.to_string());
        }
    };
    match value {
        Value::String(word) => check(word),
        Value::Sequence(all) => all.iter().for_each(|one| odd(one, found)),
        Value::Tagged(tagged) => {
            check(tagged.tag.to_string().trim_start_matches('!'));
            odd(&tagged.value, found);
        }
        Value::Mapping(map) => {
            for (key, value) in map {
                let name = key.as_str().unwrap_or_default();
                odd(key, found);
                if !OWN_KEYS.contains(&name) {
                    odd(value, found);
                    continue;
                }
                let devices = value.as_mapping().into_iter().flatten();
                devices.for_each(|(_, one)| odd(one, found));
            }
        }
        _ => {}
    }
}

fn breaking(written: &impl Serialize) -> Vec<String> {
    let text = serde_norway::to_string(written).unwrap();
    let mut found = Vec::new();
    odd(&serde_norway::from_str(&text).unwrap(), &mut found);
    found
}

/// Settings with something in every list and map, so each of their names is written.
fn full_settings() -> Settings {
    let mut tree = serde_json::to_value(Settings::default()).unwrap();
    let mut band = serde_json::to_value(klang_dsp::settings::Band {
        kind: Default::default(),
        hz: 100.0,
        gain_db: 0.0,
        q: 1.0,
    })
    .unwrap();
    band["kind"] = json!("low-shelf");
    tree["dsp"]["eq"]["bands"] = json!([band]);
    let mut settings: Settings = serde_json::from_value(tree).unwrap();

    let prefs = json!({"devices": {"My Toy_1": {"follow": "beat"}}});
    settings.haptik.prefs = serde_json::from_value(prefs).unwrap();
    settings.mix.style = serde_norway::from_str("bars: 8").unwrap();
    settings
}

#[test]
fn the_settings_file_has_no_other_names() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    full_settings().save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();

    let mut found = Vec::new();
    odd(&serde_norway::from_str(&text).unwrap(), &mut found);

    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn the_other_files_have_no_other_names() {
    let song = Song {
        artists: vec![Person::default()],
        contributors: vec![Contributor::default()],
        movements: vec![Movement::default()],
        gain: Some(ReplayGain::default()),
        ..Song::default()
    };
    let kept = Kept {
        from: Some("linux".into()),
        changed: Some(1),
        invited: vec![serde_norway::from_str("{ at: 0, why: never-heard }").unwrap()],
        songs: vec![song.clone()],
        ..Kept::default()
    };
    let listen = Listen::of(&song, 1.0, 2026, 1);
    let noted = Noted {
        album_id: "a".into(),
        day: 1,
    };
    let state = State {
        saved: Some(1),
        seen: Some(1),
    };

    assert_eq!(breaking(&kept), Vec::<String>::new(), "queue.yaml");
    assert_eq!(breaking(&[listen]), Vec::<String>::new(), "history.yaml");
    assert_eq!(breaking(&[noted]), Vec::<String>::new(), "later.yaml");
    assert_eq!(breaking(&state), Vec::<String>::new(), "serverqueue.yaml");
    // Server and user are the person's own words.
    let unsent = Unsent::default();
    assert_eq!(breaking(&[unsent]), Vec::<String>::new(), "unsent.yaml");
}

/// A guest a DJ brought is named in the queue as that DJ is in the settings.
#[test]
fn a_dj_and_its_reason_are_one_word() {
    for word in ["similar", "same-artist", "same-time", "bridge", "mood"] {
        serde_norway::from_str::<DjMode>(word).unwrap();
        let why: Guest = serde_norway::from_str(word).unwrap_or_default();
        assert_eq!(why.name(), word);
        assert_eq!(serde_norway::to_string(&why).unwrap().trim(), word);
    }
}
