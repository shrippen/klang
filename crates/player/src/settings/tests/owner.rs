//! Whose sound `dsp` holds, over `settings.yaml` and `eq-device.yaml`: whatever stops a
//! save between the two, no device loses its sound.

use super::*;
use crate::core::follow_device_sound;

const OWNER: &str = "eq-device.yaml";

fn load(file: &Path) -> Settings {
    Settings::load(file, KeyStore::Memory).unwrap()
}

fn text(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

fn preamp(settings: &Settings, device: &str) -> f32 {
    settings.device_eqs[device].preamp_db
}

/// `a` at -1 dB, `b` at -6 dB, saved with `a` open.
fn two_devices(file: &Path) -> Settings {
    let mut settings = Settings::default();
    follow_device_sound(&mut settings, Some("a"));
    settings.dsp.preamp_db = -1.0;
    follow_device_sound(&mut settings, Some("b"));
    settings.dsp.preamp_db = -6.0;
    follow_device_sound(&mut settings, Some("a"));
    settings.save(file, KeyStore::Memory).unwrap();
    settings
}

/// No write of the owner's file succeeds: its temp file cannot be made.
fn block(file: &Path) {
    std::fs::create_dir(file.with_file_name(format!("{OWNER}.tmp"))).unwrap();
}

fn unblock(file: &Path) {
    std::fs::remove_dir(file.with_file_name(format!("{OWNER}.tmp"))).unwrap();
}

/// The next start with `open`: each device still has its own.
fn starts_with(file: &Path, open: &str) {
    let mut settings = load(file);
    follow_device_sound(&mut settings, Some(open));
    let heard = if open == "a" { -1.0 } else { -6.0 };
    assert_eq!(settings.dsp.preamp_db, heard, "{open} open");
    assert_eq!(preamp(&settings, "a"), -1.0, "a, {open} open");
    assert_eq!(preamp(&settings, "b"), -6.0, "b, {open} open");
}

/// Stopped after each write of a change of device: before the first, after `settings.yaml`
/// with the owner in it, after the owner's file, and done.
#[test]
fn a_save_stopped_anywhere_loses_no_sound() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let owner = file.with_file_name(OWNER);
    let mut settings = two_devices(&file);
    starts_with(&file, "a");
    starts_with(&file, "b");

    follow_device_sound(&mut settings, Some("b"));
    block(&file);
    settings.save(&file, KeyStore::Memory).unwrap_err();
    assert_eq!(text(&owner), "device: a\n");
    starts_with(&file, "a");
    starts_with(&file, "b");
    assert!(text(&file).contains("eq-device: b"), "{}", text(&file));

    std::fs::write(&owner, "device: b\n").unwrap();
    starts_with(&file, "a");
    starts_with(&file, "b");

    unblock(&file);
    std::fs::write(&owner, "device: a\n").unwrap();
    settings.save(&file, KeyStore::Memory).unwrap();
    assert_eq!(text(&owner), "device: b\n");
    assert!(!text(&file).contains("eq-device:"), "{}", text(&file));
    starts_with(&file, "a");
    starts_with(&file, "b");
}

/// While what is open is not known, the last one is kept the same way.
#[test]
fn an_unknown_device_stopped_halfway_loses_no_sound() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let mut settings = two_devices(&file);

    follow_device_sound(&mut settings, None);
    block(&file);
    settings.save(&file, KeyStore::Memory).unwrap_err();
    assert!(text(&file).contains("eq-left: a"), "{}", text(&file));
    starts_with(&file, "a");
    starts_with(&file, "b");
}

/// Builds between 0.1 and 0.2 kept the owner in the settings: where it stands there, an
/// older build or a backup wrote it, or a save did not get further. It counts, then moves.
#[test]
fn an_owner_in_the_settings_is_the_newer_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let owner = file.with_file_name(OWNER);
    let entry = "device-eqs: { other: { preamp-db: -2.0 } }\n";
    std::fs::write(&owner, "device: older\n").unwrap();
    std::fs::write(&file, format!("eq-left: held\n{entry}")).unwrap();

    let mut settings = load(&file);
    assert_eq!(settings.sound_of(), Some("held"));
    assert_eq!(settings.eq_device, None);
    settings.save(&file, KeyStore::Memory).unwrap();
    let written = text(&file);
    assert!(!written.contains("eq-left"), "{written}");
    assert_eq!(text(&owner), "last: held\n");

    // The owner's file stands; an entry edited by hand stays.
    let edited = written.replace("preamp-db: -2.0", "preamp-db: -5.0");
    std::fs::write(&file, edited).unwrap();
    let mut settings = load(&file);
    assert_eq!(settings.sound_of(), Some("held"));
    settings.save(&file, KeyStore::Memory).unwrap();
    assert_eq!(preamp(&load(&file), "other"), -5.0);
}

/// The owner's file is not the settings: they are read, and the password is stored.
#[test]
fn an_owner_not_written_costs_neither_settings_nor_password() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(
        &file,
        "navidrome: { user: me, password: typed }\neq-device: a\n",
    )
    .unwrap();
    block(&file);

    let mut settings = load(&file);
    assert_eq!(settings.sound_of(), Some("a"));
    settings.navidrome.password = "changed".into();
    let why = settings.save(&file, KeyStore::Memory).unwrap_err();
    assert!(why.contains(OWNER), "{why}");
    let stored = secrets::read(secrets::Secret::NavidromePassword, KeyStore::Memory);
    assert_eq!(stored.unwrap(), "changed");
    assert_eq!(load(&file).sound_of(), Some("a"));
}

/// Nobody's is said in the settings too: the owner's file may still name a device.
#[test]
fn nobodys_sound_is_not_given_to_the_device_left_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let mut settings = two_devices(&file);

    settings.eq_device = None;
    block(&file);
    settings.save(&file, KeyStore::Memory).unwrap_err();
    assert_eq!(load(&file).sound_of(), None);
}
