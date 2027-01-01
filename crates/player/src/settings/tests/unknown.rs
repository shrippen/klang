//! What klang does not know in its file stays there when it saves (a later klang wrote it).

use serde_norway::Value;

use super::*;

/// Unknown names on every level, unknown words where a choice is expected.
const FUTURE: &str = "
later-top: { deep: [1, 2] }
navidrome: { url: http://music.lan, user: ada, later-navi: 1 }
audiomuse: { later-muse: yes }
output: { layout: a-later-one, volume: 0.3, later-out: x }
loudness: a-later-one
dsp:
  later-dsp: 1
  crossfeed: a-later-one
  eq:
    enabled: true
    later-eq: 1
    bands:
    - { kind: a-later-one, hz: 100.0, gain-db: 2.0, q: 1.0, later-band: 1 }
    - { kind: notch, hz: 900.0, gain-db: 0.0, q: 2.0, later-band: 2 }
  upmix: { method: a-later-one, later-upmix: 1 }
mix:
  later-mix: 1
  style: { bars: a-later-one, later-style: 1 }
haptics:
  prefs: { follow: a-later-one, later-prefs: 1, devices: { toy: { follow: a-later-one, later-toy: 1 } } }
theme: { brightness: a-later-one, later-theme: 1, accent: violet }
transcode: { kbps: 96, later-transcode: 1 }
cache: { later-cache: 1 }
dj: a-later-one
dj-mode: a-later-one
head: { middles: { Here: { front: [1.0, 0.0, 0.0, 0.0], yaw: 5.0, pitch: 0.0 }, Later: { front: a-later-one } } }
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

/// A middle klang cannot read stays, whatever becomes of the ones it can.
#[test]
fn an_unreadable_middle_stays_beside_the_others() {
    const LATER: &str = "head: { middles: { Later: { front: a-later-one } } }";
    let middle = crate::Middle {
        front: [1.0, 0.0, 0.0, 0.0],
        yaw: 5.0,
        pitch: 0.0,
    };

    // The only readable one reset.
    let (_dir, path, mut settings) = loaded(FUTURE);
    settings.head.middles.clear();
    settings.save(&path, KeyStore::Memory).unwrap();
    assert_eq!(lost_of(LATER, &path), Vec::<String>::new());

    // Nothing readable, then one set.
    let (_dir, path, mut settings) = loaded(LATER);
    settings.head.middles.insert("New".into(), middle);
    settings.save(&path, KeyStore::Memory).unwrap();
    assert_eq!(lost_of(LATER, &path), Vec::<String>::new());
    let read = Settings::load(&path, KeyStore::Memory).unwrap();
    assert!(read.head.middles.contains_key("New"));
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

/// Files the first way of keeping got wrong: empty parts, texts that look like something
/// else, secrets reached by a detour, tags on names.
const TRICKY: &[&str] = &[
    "haptics:\n",
    "navidrome:\n",
    "audiomuse:\n",
    "dsp: { eq: }\n",
    "",
    "# nothing but a comment\n",
    "navidrome: { password: hunter2 }\naudiomuse:\n",
    "navidrome: { user: 1.10 }\n",
    "navidrome: { user: 1e3 }\n",
    "navidrome: { user: 0x10 }\n",
    "navidrome: { user: 0o17 }\n",
    "navidrome: { user: +49 }\n",
    "navidrome: { user: .5 }\n",
    "navidrome: { user: True }\n",
    "navidrome: { user: ~ }\n",
    "later: &a { password: hunter2 }\nnavidrome: *a\n",
    "later: &a hunter2\nnavidrome: { password: *a }\n",
    "!later navidrome: { password: hunter2 }\n",
    "later: &a { password: hunter2 }\nnavidrome: { <<: *a }\n",
    "navidrome: { <<: { password: hunter2 } }\n",
    "navidrome: { Password: hunter2 }\n",
    "navidrome: { password: hunter2 }\nlater: [{ deeper: hunter2 }]\n",
    "audiomuse: { token: hunter2 }\nlater: { !k Token: x }\n",
    "!later notify: false\n",
    "later: { !k c: 1 }\n",
    "later: 123456789012345678901\n",
    "haptics: { prefs: { devices: { 123: { on: false } } } }\n",
];

/// What klang has of `settings`, without the secrets.
fn held(settings: &Settings) -> serde_json::Value {
    serde_json::to_value(settings).unwrap()
}

/// What is wrong after loading `text`, changing the volume, saving and loading again.
fn harm(text: &str) -> Option<String> {
    let (_dir, path) = file();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    let settings = match Settings::load(&path, KeyStore::Memory) {
        Ok(settings) => settings,
        Err(why) => return Some(format!("at loading: {why}")),
    };
    let mut louder = changed(&settings, "/output/volume", 0.5.into());
    if let Err(why) = louder.save(&path, KeyStore::Memory) {
        return Some(why);
    }

    let written = std::fs::read_to_string(&path).unwrap();
    let seen = format!("{:?}", louder.seen);
    if written.contains("hunter2") || seen.contains("hunter2") {
        return Some(format!("the secret in {written:?} or {seen}"));
    }
    match Settings::load(&path, KeyStore::Memory) {
        Ok(read) if held(&read) == held(&louder) => None,
        Ok(_) => Some(format!("read differently: {written:?}")),
        Err(why) => Some(why),
    }
}

#[test]
fn no_file_is_harmed_by_keeping() {
    let wrong: Vec<_> = TRICKY
        .iter()
        .filter_map(|text| harm(text).map(|why| format!("{text:?}: {why}")))
        .collect();

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Unquoted digits are a number to YAML and a text to the password.
#[test]
fn a_password_of_digits_is_found_elsewhere_too() {
    for later in [
        "later: &a 48151623\nnavidrome: { password: *a }",
        "navidrome: { password: 0x10 }\nlater: 16",
    ] {
        let (_dir, path, settings) = loaded(later);
        changed(&settings, "/output/volume", 0.5.into())
            .save(&path, KeyStore::Memory)
            .unwrap();

        let written = std::fs::read_to_string(&path).unwrap();
        assert!(!written.contains("later"), "{written}");
    }
}

/// The bands a save writes for `bands`, after two with something unknown were read.
fn saved_bands(bands: serde_json::Value) -> String {
    let (_dir, path, settings) = loaded(FUTURE);
    let mut made = changed(&settings, "/dsp/eq/bands", bands);
    made.save(&path, KeyStore::Memory).unwrap();
    let written = tree(&std::fs::read_to_string(&path).unwrap());
    serde_norway::to_string(&written["dsp"]["eq"]["bands"]).unwrap()
}

#[test]
fn only_a_band_that_is_the_same_and_alone_keeps_the_unknown() {
    let (_dir, _path, settings) = loaded(FUTURE);
    let read = held(&settings)["dsp"]["eq"]["bands"].clone();
    let (first, second) = (read[0].clone(), read[1].clone());
    let mut other = first.clone();
    other["hz"] = 200.0.into();
    let mut changed_second = second.clone();
    changed_second["hz"] = 300.0.into();

    // Gone, changed or twice: nothing of the first one, neither its word nor its name.
    for bands in [
        serde_json::json!([other, second]),
        serde_json::json!([first, first]),
    ] {
        let written = saved_bands(bands);
        assert!(!written.contains("a-later-one"), "{written}");
        assert!(!written.contains("later-band: 1"), "{written}");
    }
    // Moved and alone: it brings its own, the changed one has none.
    let written = saved_bands(serde_json::json!([changed_second, first]));
    assert!(written.contains("a-later-one"), "{written}");
    assert!(written.contains("later-band: 1"), "{written}");
    assert!(!written.contains("later-band: 2"), "{written}");
}

#[test]
fn a_device_named_by_a_number_can_be_removed() {
    let (_dir, path, settings) = loaded("haptics: { prefs: { devices: { 123: { on: false } } } }");
    let mut gone = changed(&settings, "/haptics/prefs/devices", serde_json::json!({}));
    gone.save(&path, KeyStore::Memory).unwrap();

    let read = Settings::load(&path, KeyStore::Memory).unwrap();
    assert_eq!(
        held(&read)["haptics"]["prefs"]["devices"],
        serde_json::json!({})
    );
}

/// Nothing changed: an empty file must not come back as the word `null`.
#[test]
fn an_empty_file_saved_as_it_is_stays_readable() {
    for text in ["", "# nothing but a comment\n", "haptics:\n"] {
        let (_dir, path, mut settings) = loaded(text);
        settings.save(&path, KeyStore::Memory).unwrap();

        Settings::load(&path, KeyStore::Memory).expect(text);
    }
}
