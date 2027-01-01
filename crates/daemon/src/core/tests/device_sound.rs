//! A device's sound the player changed is written and told to the window.

use super::*;

/// The settings as a switch of the output device leaves them.
fn switched(core: &Core) {
    let mut settings = core.settings.get();
    settings.dsp.preamp_db = -6.0;
    let sound = klang_player::DeviceEq {
        preamp_db: -6.0,
        ..Default::default()
    };
    settings.device_eqs.insert("sink:example".into(), sound);
    core.settings.set(settings);
}

#[test]
fn it_is_saved_and_told() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, "notify: false\n").unwrap();
    let mut core = Core::at(file.clone(), KeyStore::Memory);
    switched(&core);

    let told = core.keep_sound();
    let wanted = klang_wire::Property::Player(Live::Settings);
    let json = told.iter().find_map(|update| value_of(update, wanted));
    assert!(json.expect("no settings told").contains("sink:example"));

    let read = Core::at(file, KeyStore::Memory).settings.get();
    assert_eq!(read.device_eqs["sink:example"].preamp_db, -6.0);
    assert!(!read.notify);
}

#[test]
fn a_file_not_read_is_not_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, "notify: maybe\n").unwrap();
    let mut core = Core::at(file.clone(), KeyStore::Memory);
    switched(&core);

    core.keep_sound();
    assert_eq!(std::fs::read_to_string(file).unwrap(), "notify: maybe\n");
}

/// A core with `sink:b` open at -18 dB; the window may still know `sink:a`.
fn on_b(dir: &tempfile::TempDir) -> Core {
    let core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.settings.change(|settings| {
        settings.eq_device = Some("sink:b".into());
        settings.dsp.preamp_db = -18.0;
    });
    core
}

fn changes(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    pairs.iter().map(owned).collect()
}

/// Also once the service has made the news of the switch, which the window has not read.
#[test]
fn a_change_for_the_device_left_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = on_b(&dir);
    core.keep_sound();

    core.change_sound(Some("sink:a"), &changes(&[("dsp.preamp-db", "3.0")]));
    assert_eq!(core.settings.get().dsp.preamp_db, -18.0);

    core.change_sound(Some("sink:b"), &changes(&[("dsp.preamp-db", "-6.0")]));
    assert_eq!(core.settings.get().dsp.preamp_db, -6.0);
}

#[test]
fn what_belongs_together_is_taken_whole_or_not_at_all() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = on_b(&dir);
    let broken = [("dsp.eq.enabled", "true"), ("dsp.preamp-db", "\"loud\"")];
    core.change_sound(Some("sink:b"), &changes(&broken));
    assert!(!core.settings.get().dsp.eq.enabled);

    // Only what a device has its own of goes this way.
    let other = [("dsp.eq.enabled", "true"), ("output.volume", "0.25")];
    core.change_sound(Some("sink:b"), &changes(&other));
    assert!(!core.settings.get().dsp.eq.enabled);
    assert_ne!(core.settings.get().output.volume, 0.25);
}

/// While it is not known what is open, the window's device is the last one known.
#[test]
fn an_unknown_device_is_still_the_last_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = on_b(&dir);
    core.settings.change(|settings| {
        settings.eq_left = settings.eq_device.take();
    });

    core.change_sound(Some("sink:a"), &changes(&[("dsp.preamp-db", "3.0")]));
    assert_eq!(core.settings.get().dsp.preamp_db, -18.0);
    core.change_sound(Some("sink:b"), &changes(&[("dsp.preamp-db", "-6.0")]));
    assert_eq!(core.settings.get().dsp.preamp_db, -6.0);
}

/// As from the command line, which names no device.
#[test]
fn a_single_setting_is_for_the_device_there_now() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = on_b(&dir);
    core.settings_json();
    core.settings
        .change(|settings| settings.eq_device = Some("sink:c".into()));

    core.change("dsp.preamp-db", "-6.0");
    assert_eq!(core.settings.get().dsp.preamp_db, -6.0);
    assert_eq!(core.settings.get().eq_device.as_deref(), Some("sink:c"));
}

/// The window is told the device, not how it is kept.
#[test]
fn the_window_is_told_whose_sound_it_shows() {
    let dir = tempfile::tempdir().unwrap();
    let core = on_b(&dir);
    let said = || {
        let told: serde_json::Value = serde_json::from_str(&core.settings_json()).unwrap();
        told["sound-of"].clone()
    };
    assert_eq!(said(), serde_json::json!({"id": "sink:b", "unsure": false}));

    core.settings.change(|settings| {
        settings.eq_left = settings.eq_device.take();
    });
    assert_eq!(said(), serde_json::json!({"id": "sink:b", "unsure": true}));

    core.settings.change(|settings| settings.eq_left = None);
    assert_eq!(said(), serde_json::Value::Null);
}
