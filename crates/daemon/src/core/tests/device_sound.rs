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

/// A write made for the device the window was shown does not land on the next one.
#[test]
fn a_write_for_the_device_left_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let open = |core: &Core, id: &str| {
        core.settings
            .change(|settings| settings.eq_device = Some(id.into()));
    };
    open(&core, "sink:a");
    core.settings_json();
    open(&core, "sink:b");

    core.change("dsp.preamp-db", "-6.0");
    core.change("output.volume", "0.5");
    let settings = core.settings.get();
    assert_eq!(settings.dsp.preamp_db, 0.0);
    assert_eq!(settings.output.volume, 0.5);

    // Told of the new one, it writes again.
    core.settings_json();
    core.change("dsp.preamp-db", "-6.0");
    assert_eq!(core.settings.get().dsp.preamp_db, -6.0);
}
