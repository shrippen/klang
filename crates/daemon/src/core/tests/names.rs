//! The names of settings the window uses, read from its QML and checked against the
//! settings: the compiler does not see a name in a text.

use std::fs;
use std::path::Path;

use super::*;

const QML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/qml");

/// What passes a name to the service.
const CALLS: [&str; 3] = ["page.set(\"", "page.get(\"", "setSetting(\""];

/// Where a file reads the settings it parsed: the file, its name for them, and the part of
/// the settings that name stands for.
const READS: [(&str, &str, &str); 19] = [
    ("Booklet.qml", "settings", ""),
    ("ModePage.qml", "settings", ""),
    ("modes/Haut.qml", "settings", ""),
    ("volume.js", "settings", ""),
    ("dj.js", "settings", ""),
    ("soundpath.js", "settings", ""),
    ("soundpath.js", "dsp", "dsp"),
    ("soundpath.js", "out", "output"),
    ("signalpath.js", "dsp", "dsp"),
    ("NavidromeRows.qml", "rows.settings", "navidrome"),
    ("playlists.js", "navidrome", "navidrome"),
    ("OwnTheme.qml", "theme", "theme"),
    ("EqEditor.qml", "eq", "dsp.eq"),
    ("EqEditor.qml", "editor.chosen", "dsp.eq.bands.0"),
    ("EqEditor.qml", "next", "dsp.eq.bands.0"),
    ("EqGraph.qml", "band", "dsp.eq.bands.0"),
    ("EqGraph.qml", "next", "dsp.eq.bands.0"),
    ("eq.js", "b", "dsp.eq.bands.0"),
    // A preset is a band too, and a kind of band has an id and two names.
    ("eq.js", "band", "dsp.eq.bands.0"),
];

/// The QML and script files of the window, without Kante's and the tests.
fn sources(folder: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.strip_prefix(QML).unwrap().display().to_string();
        if path.is_dir() {
            if name != "Kante" && name != "tests" {
                sources(&path, found);
            }
            continue;
        }
        if name.ends_with(".qml") || name.ends_with(".js") {
            found.push((name, fs::read_to_string(&path).unwrap()));
        }
    }
}

fn all_sources() -> Vec<(String, String)> {
    let mut found = Vec::new();
    sources(Path::new(QML), &mut found);
    found
}

/// Keys the pages pass to `setSetting`.
fn page_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for (_, text) in all_sources() {
        for call in CALLS {
            let parts = text.split(call).skip(1);
            keys.extend(
                parts
                    .filter_map(|part| part.split('"').next())
                    .map(String::from),
            );
        }
    }
    keys.sort();
    keys.dedup();
    keys
}

fn word(text: &str) -> usize {
    text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(text.len())
}

/// The names read from `variable` in `line`: `dsp.eq.enabled` or `b["gain-db"]`.
fn chains(line: &str, variable: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    for (at, _) in line.match_indices(variable) {
        let before = line[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || "_.\"".contains(c)) {
            continue;
        }
        let mut rest = &line[at + variable.len()..];
        let mut chain = Vec::new();
        loop {
            if let Some(after) = rest.strip_prefix('.') {
                let end = word(after);
                chain.push(after[..end].to_string());
                rest = &after[end..];
            } else if let Some((key, after)) =
                rest.strip_prefix("[\"").and_then(|r| r.split_once("\"]"))
            {
                chain.push(key.to_string());
                rest = after;
            } else {
                break;
            }
        }
        if !chain.is_empty() {
            found.push(chain);
        }
    }
    found
}

/// Settings with a band, so a band's names are there to be found.
fn tree() -> Value {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let mut tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
    let band = klang_dsp_band();
    tree["dsp"]["eq"]["bands"] = json!([band]);
    tree
}

/// A band as the settings write it.
fn klang_dsp_band() -> Value {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let asked = r#"[{"kind":"peak","hz":100.0,"q":1.0,"gain-db":0.0}]"#;
    core.set_setting("dsp.eq.bands", asked).unwrap();
    let tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
    tree["dsp"]["eq"]["bands"][0].clone()
}

/// The names of `chain` that are not below `from`. A value ends it: what follows is a
/// method of a text, a number or a list.
fn unknown(from: &Value, chain: &[String]) -> Option<String> {
    let mut at = from;
    for name in chain {
        let Value::Object(map) = at else {
            return None;
        };
        match map.get(name) {
            Some(below) => at = below,
            None => return Some(name.clone()),
        }
    }
    None
}

/// What `text` reads from `variable` that is not below `from`.
fn missing_reads(text: &str, variable: &str, from: &Value) -> Vec<String> {
    // A kind of band in `eq.js` is not a band, and `next` is a list of bands elsewhere.
    const NOT_SETTINGS: [&str; 5] = ["id", "de", "en", "splice", "length"];

    let code = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default());
    let chains = code.flat_map(|line| chains(line, variable));
    chains
        .filter_map(|chain| unknown(from, &chain))
        .filter(|name| !NOT_SETTINGS.contains(&name.as_str()))
        .collect()
}

#[test]
fn every_key_of_the_pages_is_a_setting() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let keys = page_keys();
    assert!(keys.len() > 25, "found only {keys:?}");

    let tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
    let mut missing = Vec::new();
    for key in keys {
        let value = tree
            .pointer(&format!("/{}", key.replace('.', "/")))
            .cloned()
            .unwrap_or(Value::Null);
        if core.set_setting(&key, &value.to_string()).is_err() {
            missing.push(key);
        }
    }

    assert!(missing.is_empty(), "no such setting: {missing:?}");
}

#[test]
fn every_name_the_window_reads_is_a_setting() {
    let tree = tree();
    let sources = all_sources();
    let mut missing = Vec::new();
    for (file, variable, part) in READS {
        let text = &sources.iter().find(|(name, _)| name == file).unwrap().1;
        let pointer: String = part
            .split('.')
            .filter(|p| !p.is_empty())
            .map(|p| format!("/{p}"))
            .collect();
        let from = tree.pointer(&pointer).expect(part);
        for name in missing_reads(text, variable, from) {
            missing.push(format!("{file}: {variable}.{name}"));
        }
    }

    assert!(missing.is_empty(), "no such setting: {missing:?}");
}

/// The equalizer writes bands: the names it makes one of, and those its fields change.
#[test]
fn the_equalizer_makes_bands_of_the_settings_names() {
    let band = klang_dsp_band();
    let sources = all_sources();
    let text = |file: &str| &sources.iter().find(|(name, _)| name == file).unwrap().1;

    let made = text("eq.js").split("function band(").nth(1).unwrap();
    let made = made.split('{').nth(2).unwrap().split('}').next().unwrap();
    let mut names: Vec<&str> = made
        .split(',')
        .filter_map(|pair| pair.split_once(':'))
        .map(|(name, _)| name.trim().trim_matches('"'))
        .collect();
    assert_eq!(names.len(), 4, "{names:?}");
    let fields = text("EqEditor.qml").split("key: \"").skip(1);
    names.extend(fields.filter_map(|part| part.split('"').next()));

    let missing: Vec<_> = names
        .iter()
        .filter(|name| band.get(**name).is_none())
        .collect();
    assert!(missing.is_empty(), "no such setting of a band: {missing:?}");
}
