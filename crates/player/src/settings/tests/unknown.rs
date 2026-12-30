//! What klang does not know in its file stays there when it saves (a later klang wrote it).

use serde_norway::Value;

use super::*;

/// Unknown names on every level, unknown words and shapes where a choice is expected.
const FUTURE: &str = "
later-top: { deep: [1, 2] }
navidrome: { url: http://music.lan, user: ada, later-navi: 1 }
audiomuse: { later-muse: yes }
output: { layout: a-later-one, volume: 0.3, later-out: x }
loudness: !later 3
dsp:
  later-dsp: 1
  crossfeed: { strength: 2 }
  eq:
    enabled: true
    later-eq: 1
    bands:
    - { kind: a-later-one, hz: 100.0, gain-db: 2.0, q: 1.0, later-band: 1 }
    - { kind: notch, hz: 900.0, gain-db: 0.0, q: 2.0, later-band: 2 }
  upmix: { method: a-later-one, later-upmix: 1 }
mix:
  later-mix: 1
  style: { bars: !beats 4, later-style: 1 }
haptics:
  prefs: { follow: a-later-one, later-prefs: 1, devices: { toy: { follow: a-later-one, later-toy: 1 } } }
theme: { brightness: a-later-one, later-theme: 1, accent: violet }
transcode: { kbps: 96, later-transcode: 1 }
cache: { later-cache: 1 }
dj: a-later-one
dj-mode: a-later-one
";

fn tree(text: &str) -> Value {
    serde_norway::from_str(text).unwrap()
}

/// Where `whole` lacks or changes something `part` says.
fn lost(part: &Value, whole: &Value, at: &str, found: &mut Vec<String>) {
    match (part, whole) {
        (Value::Mapping(part), Value::Mapping(whole)) => {
            for (key, value) in part {
                let at = format!("{at}.{}", key.as_str().unwrap_or("?"));
                match whole.get(key) {
                    Some(there) => lost(value, there, &at, found),
                    None => found.push(at),
                }
            }
        }
        (Value::Sequence(part), Value::Sequence(whole)) if part.len() == whole.len() => {
            for (index, (part, whole)) in part.iter().zip(whole).enumerate() {
                lost(part, whole, &format!("{at}.{index}"), found);
            }
        }
        _ if part != whole => found.push(at.to_string()),
        _ => {}
    }
}

fn lost_of(part: &str, file: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let written = tree(&std::fs::read_to_string(file).unwrap());
    lost(&tree(part), &written, "", &mut found);
    found
}

fn loaded(text: &str) -> (tempfile::TempDir, PathBuf, Settings) {
    let (dir, path) = file();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    let settings = Settings::load(&path, KeyStore::Memory).unwrap();
    (dir, path, settings)
}

/// As the service changes a value: through the settings' JSON.
fn changed(settings: &Settings, pointer: &str, value: serde_json::Value) -> Settings {
    let mut tree = serde_json::to_value(settings).unwrap();
    *tree.pointer_mut(pointer).expect(pointer) = value;
    let made: Settings = serde_json::from_value(tree).unwrap();
    made.with_secrets_of(settings)
}

#[test]
fn what_is_unknown_survives_a_save() {
    let (_dir, path, settings) = loaded(FUTURE);
    let mut settings = changed(&settings, "/notify", false.into());

    settings.save(&path, KeyStore::Memory).unwrap();

    assert_eq!(lost_of(FUTURE, &path), Vec::<String>::new());
    let read = Settings::load(&path, KeyStore::Memory).unwrap();
    assert!(!read.notify);
}

#[test]
fn a_second_save_writes_the_same() {
    let (_dir, path, mut settings) = loaded(FUTURE);
    settings.save(&path, KeyStore::Memory).unwrap();
    let first = std::fs::read_to_string(&path).unwrap();

    settings.save(&path, KeyStore::Memory).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    let mut again = Settings::load(&path, KeyStore::Memory).unwrap();
    again.save(&path, KeyStore::Memory).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
}

#[test]
fn a_value_the_person_changes_is_written() {
    let (_dir, path, settings) = loaded(FUTURE);
    let mut settings = changed(&settings, "/dj-mode", "similar".into());
    settings.save(&path, KeyStore::Memory).unwrap();
    assert!(lost_of("dj-mode: similar\ndj: a-later-one", &path).is_empty());

    // Back to the default: the unknown word does not return.
    let mut settings = changed(&settings, "/dj-mode", "discover".into());
    settings.save(&path, KeyStore::Memory).unwrap();
    assert_eq!(lost_of("dj-mode: discover", &path), Vec::<String>::new());
}

#[test]
fn a_band_keeps_what_is_unknown_in_it() {
    let (_dir, path, settings) = loaded(FUTURE);
    let mut moved = changed(&settings, "/dsp/eq/bands/0/gain-db", 4.0.into());
    moved.save(&path, KeyStore::Memory).unwrap();
    let bands = "dsp: { eq: { bands: [
        { kind: a-later-one, gain-db: 4.0, later-band: 1 }, { kind: notch, later-band: 2 }] } }";
    assert_eq!(lost_of(bands, &path), Vec::<String>::new());

    // The first one is taken out: the other one keeps its own.
    let second = serde_json::to_value(&moved).unwrap()["dsp"]["eq"]["bands"][1].clone();
    let mut fewer = changed(&moved, "/dsp/eq/bands", serde_json::json!([second]));
    fewer.save(&path, KeyStore::Memory).unwrap();
    let bands = "dsp: { eq: { bands: [{ kind: notch, later-band: 2 }] } }";
    assert_eq!(lost_of(bands, &path), Vec::<String>::new());
}

#[test]
fn a_secret_is_never_written_back() {
    let texts = [
        "navidrome: { password: hunter2, later: 1 }\naudiomuse: { token: t0ken }\n",
        // A tag does not keep a section or a name from being read.
        "navidrome: !later { password: hunter2 }\naudiomuse: { !later token: t0ken }\n",
    ];
    for text in texts {
        let (_dir, path, mut settings) = loaded(text);
        let moved = std::fs::read_to_string(&path).unwrap();
        settings.save(&path, KeyStore::Memory).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();

        for written in [moved, saved] {
            assert!(!written.contains("hunter2"), "{written}");
            assert!(!written.contains("t0ken"), "{written}");
        }
        assert_eq!(settings.navidrome.password, "hunter2");
    }
}
