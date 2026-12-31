/// The demo's lists and log live in the folder it is opened in, not beside the real cache.
#[test]
fn the_demo_keeps_its_files_in_the_folder_given() {
    let dir = tempfile::tempdir().unwrap();
    // Silent whatever the environment says: the named device wins.
    let mut silent = super::Settings::default();
    silent.output.device = Some("alsa:null".to_string());
    let settings = super::SettingsCell::new(silent);
    let player = super::Player::demo_in(&settings, dir.path()).unwrap();
    player.library().note_later("a", 1).unwrap();
    let kept = dir.path().join("later.yaml").exists();
    assert!(kept);
}

/// A real card chosen in the settings of a headless run is not opened.
#[test]
fn a_headless_run_stays_silent_whatever_is_chosen() {
    let silent = Some("alsa:null".to_string());
    let chosen = super::demo_device(Some("alsa:hw:0".to_string()), silent.clone());
    assert_eq!(chosen, silent);
}

/// A test build's silent device stays, whatever the environment says.
#[test]
fn the_silent_device_wins_over_the_environment() {
    let named = Some("alsa:null".to_string());
    let chosen = super::demo_device(named, Some("alsa:hw:0".to_string()));
    assert_eq!(chosen.as_deref(), Some("alsa:null"));
    assert_eq!(
        super::demo_device(None, Some("x".into())).as_deref(),
        Some("x")
    );
}
