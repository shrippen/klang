use super::*;
use crate::secrets;

/// A settings file of its own for a test.
fn file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    (dir, file)
}

#[test]
fn notify_is_on_unless_the_file_says_off() {
    assert!(Settings::default().notify);
    let (_dir, file) = file();
    std::fs::write(&file, "output: { volume: 0.5 }\n").unwrap();
    let kept = Settings::load(&file, KeyStore::Memory).unwrap();
    std::fs::write(&file, "notify: false\n").unwrap();
    let off = Settings::load(&file, KeyStore::Memory).unwrap();
    assert!(kept.notify);
    assert!(!off.notify);
}

#[test]
fn the_output_is_shared_unless_the_file_says_exclusive() {
    let (_dir, file) = file();
    // A file from before the value.
    std::fs::write(&file, "output: { volume: 0.5 }\n").unwrap();
    let old = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(old.output.sharing, OutputSharing::Shared);

    let mut set = old;
    set.output.device = Some("alsa:front:CARD=USB,DEV=0".into());
    set.output.sharing = OutputSharing::Exclusive;
    set.save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let back = Settings::load(&file, KeyStore::Memory).unwrap();

    assert!(text.contains("sharing: exclusive"), "{text}");
    assert_eq!(back.output, set.output);
    assert_eq!(back.engine().sharing, klang_engine::Sharing::Exclusive);
}

#[test]
fn a_card_alone_follows_the_songs_rates_unless_the_file_says_fixed() {
    let (_dir, file) = file();
    // A file from before the value.
    std::fs::write(&file, "output: { sharing: exclusive }\n").unwrap();
    let old = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(old.output.rates, OutputRates::Follow);
    assert_eq!(old.engine().rates, klang_engine::Rates::Follow);

    let mut set = old;
    set.output.rates = OutputRates::Fixed;
    set.save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let back = Settings::load(&file, KeyStore::Memory).unwrap();

    assert!(text.contains("rates: fixed"), "{text}");
    assert_eq!(back.engine().rates, klang_engine::Rates::Fixed);
}

/// The default device is never taken alone; the wish stays kept.
#[test]
fn the_engine_starts_shared_without_a_chosen_device() {
    let mut settings = Settings::default();
    settings.output.sharing = OutputSharing::Exclusive;
    assert_eq!(settings.engine().sharing, klang_engine::Sharing::Shared);
}

#[test]
fn transcode_is_original_unless_the_file_says_otherwise() {
    let (_dir, file) = file();
    std::fs::write(&file, "notify: false\n").unwrap();
    let missing = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(missing.transcode.delivery(), Delivery::Original);

    let mut set = Settings {
        transcode: Transcode {
            format: TransferFormat::Mp3,
            kbps: 320,
        },
        ..Settings::default()
    };
    set.save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let back = Settings::load(&file, KeyStore::Memory).unwrap();

    assert!(text.contains("format: mp3"), "{text}");
    assert_eq!(back.transcode, set.transcode);
    assert_eq!(
        back.transcode.delivery(),
        Delivery::Transcoded {
            codec: Codec::Mp3,
            max_kbps: 320
        }
    );
}

#[test]
fn the_password_is_kept_but_never_written_to_the_file() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.audiomuse.token = "t0ken".into();
    settings.save(&file, KeyStore::Memory).unwrap();

    let text = std::fs::read_to_string(&file).unwrap();
    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    assert!(
        !text.contains("hunter2") && !text.contains("t0ken"),
        "{text}"
    );
    assert_eq!(loaded.navidrome.password, "hunter2");
    assert_eq!(loaded.audiomuse.token, "t0ken");
}

#[test]
fn a_password_in_the_file_moves_to_the_key_store() {
    let (_dir, file) = file();
    std::fs::write(
        &file,
        "navidrome: {url: http://x, user: me, password: hunter2}",
    )
    .unwrap();

    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(loaded.navidrome.password, "hunter2");
    assert!(!text.contains("hunter2"), "still in the file: {text}");
    assert!(text.contains("http://x"), "the rest was lost: {text}");
}

#[test]
fn a_password_moved_leaves_the_kept_token() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.audiomuse.token = "t0ken".into();
    settings.save(&file, KeyStore::Memory).unwrap();
    std::fs::write(&file, "navidrome: {password: hunter2}").unwrap();

    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(loaded.navidrome.password, "hunter2");
    assert_eq!(loaded.audiomuse.token, "t0ken");
}

#[test]
fn a_closed_key_store_fails_the_load_and_keeps_the_secret() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.save(&file, KeyStore::Memory).unwrap();

    secrets::memory::close(true);
    let why = Settings::load(&file, KeyStore::Memory).unwrap_err();
    secrets::memory::close(false);
    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    assert!(why.contains("key store"), "{why}");
    assert_eq!(loaded.navidrome.password, "hunter2");
}

#[test]
fn a_settings_file_that_is_a_link_keeps_its_password() {
    let (_dir, file) = file();
    let dir = file.parent().unwrap().to_path_buf();
    let target = dir.join("dotfiles.yaml");
    std::fs::write(&target, "navidrome: {password: hunter2}").unwrap();
    std::os::unix::fs::symlink(&target, &file).unwrap();

    let moved = Settings::load(&file, KeyStore::Memory).unwrap();
    let again = Settings::load(&file, KeyStore::Memory).unwrap();
    let still_link = std::fs::symlink_metadata(&file).unwrap().is_symlink();
    let target_text = std::fs::read_to_string(&target).unwrap();
    assert_eq!(moved.navidrome.password, "hunter2");
    assert_eq!(again.navidrome.password, "hunter2");
    assert!(still_link, "the link became a file");
    assert!(
        !target_text.contains("hunter2"),
        "still in the link's target: {target_text}"
    );
}

#[test]
fn a_file_that_cannot_lose_its_password_says_so() {
    use std::os::unix::fs::PermissionsExt;

    let (_dir, file) = file();
    let dir = file.parent().unwrap().to_path_buf();
    std::fs::write(&file, "navidrome: {password: hunter2}").unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();

    let why = Settings::load(&file, KeyStore::Memory).unwrap_err();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(why.contains("by hand"), "{why}");
    assert!(!why.contains("hunter2"), "{why}");
}

#[test]
fn a_change_beside_the_secrets_needs_no_key_store() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.save(&file, KeyStore::Memory).unwrap();

    settings.output.volume = 0.5;
    secrets::memory::close(true);
    let saved = settings.save(&file, KeyStore::Memory);
    secrets::memory::close(false);
    assert!(saved.is_ok(), "{saved:?}");
}

#[test]
fn a_secret_refused_by_a_locked_store_does_not_stop_the_file() {
    let (_dir, file) = file();
    let mut settings = Settings::default();

    secrets::memory::close(true);
    settings.navidrome.password = "hunter2".into();
    let refused = settings.save(&file, KeyStore::Memory);
    settings.output.volume = 0.5;
    let volume = settings.save(&file, KeyStore::Memory);
    secrets::memory::close(false);
    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    assert!(
        refused.is_err() && volume.is_err(),
        "the locked store is not reported"
    );
    assert_eq!(loaded.output.volume, 0.5);
}

#[test]
fn a_file_that_cannot_be_written_is_named() {
    use std::os::unix::fs::PermissionsExt;

    let (_dir, file) = file();
    let dir = file.parent().unwrap().to_path_buf();
    let locked = dir.join("dotfiles");
    std::fs::create_dir_all(&locked).unwrap();
    let target = locked.join("klang.yaml");
    std::fs::write(&target, "{}").unwrap();
    std::os::unix::fs::symlink(&target, &file).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();

    let why = Settings::default()
        .save(&file, KeyStore::Memory)
        .unwrap_err();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(why.contains("klang.yaml"), "{why}");
}

#[test]
fn clearing_a_password_in_a_closed_key_store_fails() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.save(&file, KeyStore::Memory).unwrap();

    settings.navidrome.password.clear();
    secrets::memory::close(true);
    let cleared = settings.save(&file, KeyStore::Memory);
    secrets::memory::close(false);
    assert!(cleared.is_err(), "the old password would come back");
}

#[test]
fn a_password_cleared_is_gone_from_the_key_store() {
    let (_dir, file) = file();
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.save(&file, KeyStore::Memory).unwrap();
    settings.navidrome.password.clear();
    settings.save(&file, KeyStore::Memory).unwrap();

    let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(loaded.navidrome.password, "");
}

#[test]
fn an_empty_file_is_the_defaults() {
    let settings: Settings = serde_norway::from_str("{}").unwrap();
    assert_eq!(settings, Settings::default());
}

#[test]
fn settings_round_trip() {
    let mut settings = Settings::default();
    settings.output.layout = Layout::Surround51;
    settings.mix.mode = MixMode::Crossfade;
    let text = serde_norway::to_string(&settings).unwrap();
    assert_eq!(serde_norway::from_str::<Settings>(&text).unwrap(), settings);
}

#[test]
fn save_leaves_an_existing_file_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, "{}").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();

    Settings::default().save(&file, KeyStore::Memory).unwrap();

    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn a_load_error_does_not_quote_the_values() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, "output: {volume: hunter2}").unwrap();

    let why = Settings::load(&file, KeyStore::Memory).unwrap_err();

    assert!(!why.contains("hunter2"), "{why}");
    assert!(why.contains("line 1"), "{why}");
}

#[test]
fn a_temp_file_left_behind_is_taken_over_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("new").join("settings.yaml");
    // The folder is made with the first save.
    Settings::default().save(&file, KeyStore::Memory).unwrap();
    let temp = dir.path().join("new").join("settings.yaml.tmp");
    std::fs::write(&temp, "x".repeat(10_000)).unwrap();
    std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();

    Settings::default().save(&file, KeyStore::Memory).unwrap();
    let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
    let back = Settings::load(&file, KeyStore::Memory);
    let left = temp.exists();
    assert_eq!(mode, 0o600);
    assert_eq!(back, Ok(Settings::default()));
    assert!(!left);
}

/// `klang.conf` and `klang.yaml` beside each other do not share a temp file.
#[test]
fn the_temp_file_is_named_after_the_whole_file_name() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("klang.yaml.tmp")).unwrap();

    let saved = Settings::default().save(&dir.path().join("klang.conf"), KeyStore::Memory);
    assert_eq!(saved, Ok(()));
}

#[test]
fn the_own_theme_is_kept_and_starts_dark_yellow_warm() {
    let (_dir, file) = file();
    // A file from before the value.
    std::fs::write(&file, "notify: false\n").unwrap();
    let old = Settings::load(&file, KeyStore::Memory).unwrap();
    let mut set = old.clone();
    set.theme = Theme {
        brightness: Brightness::Light,
        accent: "violet".into(),
        tone: "cool".into(),
        from: AccentFrom::Cover,
        ..Theme::default()
    };
    set.save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let back = Settings::load(&file, KeyStore::Memory).unwrap();

    assert_eq!(old.theme, Theme::default());
    assert_eq!(
        (
            old.theme.brightness,
            old.theme.accent.as_str(),
            old.theme.tone.as_str(),
            old.theme.from
        ),
        (Brightness::Dark, "yellow", "warm", AccentFrom::Chosen)
    );
    assert!(text.contains("from: cover"), "{text}");
    assert_eq!(back.theme, set.theme);
}

#[test]
fn an_unknown_look_is_kantes_own_and_the_file_still_reads() {
    let (_dir, file) = file();
    for theme in [
        "theme: { brightness: pink, from: moon, accent: 7, tone: [a] }",
        "theme: pink",
        "theme:",
        "theme: { brightness: , from: { x: 1 } }",
    ] {
        std::fs::write(&file, format!("notify: false\n{theme}\n")).unwrap();
        let read = Settings::load(&file, KeyStore::Memory).expect(theme);

        assert_eq!(read.theme, Theme::default(), "{theme}");
        assert!(!read.notify, "{theme}: the rest is read");
    }
}

// The style is the window's word, beside the colours of "own": kept even if unknown.
#[test]
fn the_style_is_a_word_and_stays_as_written() {
    let (_dir, file) = file();
    std::fs::write(&file, "theme: { style: neon, accent: red }\n").unwrap();
    let mut read = Settings::load(&file, KeyStore::Memory).unwrap();
    read.save(&file, KeyStore::Memory).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();

    assert!(text.contains("style: neon"), "{text}");
    assert!(text.contains("accent: red"), "{text}");
}

// The key as `docs/player/globe.md` names it.
#[test]
fn the_yes_to_radio_browser_is_read_from_the_file() {
    let (_dir, file) = file();
    let read = |text: &str| {
        std::fs::write(&file, text).unwrap();
        Settings::load(&file, KeyStore::Memory)
            .unwrap()
            .radio_browser
    };

    assert!(!read("notify: false\n"));
    assert!(read("radio-browser: true\n"));
}

/// The names in the file are for good; one unknown leaves the rest of the file readable.
#[test]
fn an_unknown_dj_or_mode_reads_as_the_default() {
    let read = |yaml: &str| serde_norway::from_str::<Settings>(yaml).expect("readable");

    let kept = read("dj: often\ndj-mode: same-time\nnotify: false\n");
    assert_eq!((kept.dj, kept.dj_mode), (Dj::Often, DjMode::SameTime));
    for odd in ["a-later-one", "5", "null", "[1]", "{ a: 1 }"] {
        let odd = read(&format!("dj: {odd}\ndj-mode: {odd}\nnotify: false\n"));
        assert_eq!((odd.dj, odd.dj_mode), (Dj::Off, DjMode::Discover));
        assert!(!odd.notify);
    }
}

/// A later klang may know another source; this one has no yes to its camera.
#[test]
fn an_unknown_head_source_switches_following_off() {
    let read = |yaml: &str| serde_norway::from_str::<Settings>(yaml).expect("readable");

    for odd in ["airpods", "7", "~", "[1]", "{ a: 1 }"] {
        let yaml = format!("head: {{ follow: true, source: {odd}, camera: A }}\n");
        let head = read(&yaml).head;
        assert!(!head.follow, "followed with the source {odd}");
        assert_eq!(head.camera.as_deref(), Some("A"));
    }
    assert!(read("head: { follow: true }\n").head.follow);
    assert!(read("head: { follow: true, source: webcam }\n").head.follow);
}

/// A later klang may keep more or less of a middle; the rest of the file still counts.
#[test]
fn a_camera_middle_not_understood_is_dropped_alone() {
    let (_dir, file) = file();
    let kept = "{ front: [1, 0, 0, 0], yaw: 5, pitch: -3 }";

    for odd in ["{ front: [1, 0, 0, 0], yaw: 5 }", "a-later-one", "~"] {
        let yaml = format!("notify: false\nhead: {{ middles: {{ A: {kept}, B: {odd} }} }}\n");
        std::fs::write(&file, yaml).unwrap();
        let settings = Settings::load(&file, KeyStore::Memory).expect(odd);

        assert!(!settings.notify);
        let names: Vec<&String> = settings.head.middles.keys().collect();
        assert_eq!(names, ["A"], "{odd}");
    }
}

/// What is written is read by every later klang: none of these may change.
#[test]
fn the_dj_and_its_modes_are_written_by_these_names() {
    let modes = [
        (DjMode::Discover, "discover"),
        (DjMode::Similar, "similar"),
        (DjMode::SameArtist, "same-artist"),
        (DjMode::SameTime, "same-time"),
        (DjMode::Bridge, "bridge"),
        (DjMode::Mood, "mood"),
    ];
    for (dj_mode, name) in modes {
        let settings = Settings {
            dj_mode,
            ..Settings::default()
        };
        let written = serde_norway::to_string(&settings).unwrap();
        assert!(written.contains(&format!("dj-mode: {name}\n")), "{written}");
    }

    let levels = [
        (Dj::Off, "off"),
        (Dj::Rare, "rare"),
        (Dj::Sometimes, "sometimes"),
        (Dj::Often, "often"),
    ];
    for (dj, name) in levels {
        let settings = Settings {
            dj,
            ..Settings::default()
        };
        let written = serde_norway::to_string(&settings).unwrap();
        // YAML quotes `off`.
        let line = written.lines().find(|line| line.starts_with("dj: "));
        assert_eq!(
            line.map(|line| line[4..].trim_matches('\'')),
            Some(name),
            "{written}"
        );
    }
}

/// Every word in the file a later klang may know and this one does not: the file stays
/// readable and only that value falls back.
#[test]
fn unknown_words_never_keep_the_settings_from_being_read() {
    let yaml = "
navidrome: { url: http://music.lan, user: ada }
loudness: a-later-one
output: { layout: a-later-one, sharing: a-later-one, rates: a-later-one, volume: 0.3 }
dsp:
  preamp-db: -3.0
  crossfeed: a-later-one
  hearing: a-later-one
  upmix: { layout: a-later-one, method: a-later-one }
  eq:
    enabled: true
    bands: [{ kind: a-later-one, hz: 100.0, gain-db: 2.0, q: 1.0 }]
mix:
  mode: a-later-one
  audiomuse: a-later-one
  style:
    mid-dip: a-later-one
    high-swap: a-later-one
    phrases: a-later-one
    bars: a-later-one
    key-rule: a-later-one
transcode: { format: a-later-one, kbps: 96 }
haptics:
  url: ws://toys.lan
  prefs: { master: 0.2, follow: a-later-one, devices: { toy: { device-cap: 0.4, follow: a-later-one } } }
";
    let read: Settings = serde_norway::from_str(yaml).expect("readable");
    let usual = Settings::default();

    assert_eq!(read.navidrome.url, "http://music.lan");
    assert_eq!(read.loudness, usual.loudness);
    assert_eq!(
        (read.output.layout, read.output.volume),
        (usual.output.layout, 0.3)
    );
    assert_eq!(read.output.sharing, usual.output.sharing);
    assert_eq!(read.dsp.preamp_db, -3.0);
    assert_eq!(read.dsp.eq.bands.len(), 1);
    assert_eq!(read.dsp.upmix, usual.dsp.upmix);
    assert_eq!(read.mix.mode, usual.mix.mode);
    assert_eq!(read.mix.style, usual.mix.style);
    assert_eq!(
        (read.transcode.format, read.transcode.kbps),
        (usual.transcode.format, 96)
    );
    assert_eq!(read.haptik.prefs.master, 0.2);
    assert_eq!(read.haptik.prefs.device("toy").device_cap, 0.4);
}

/// The one choice that may be a number: written as that number, without a tag, which a
/// person editing the file would have to know.
#[test]
fn a_fixed_length_of_the_mix_is_read_back() {
    let read = |bars: &str| {
        let yaml = format!("mix: {{ style: {{ bars: {bars} }} }}\nnotify: false\n");
        serde_norway::from_str::<Settings>(&yaml).expect("readable")
    };

    let fixed = read("8");
    let written = serde_norway::to_string(&fixed).unwrap();
    assert!(written.contains("bars: 8\n"), "{written}");
    assert_ne!(fixed.mix.style, Settings::default().mix.style);
    // The forms from before, and one a later klang may write.
    for other in ["!fixed 8", "{ fixed: 8 }", "!beats 4"] {
        let later = read(other);
        assert_eq!(later.mix.style, Settings::default().mix.style, "{other}");
        assert!(!later.notify);
    }
}

/// Every shape a later klang may write where this one expects a choice.
const SHAPES: &[&str] = &[
    "a-later-one",
    "5",
    "~",
    "[1, 2]",
    "{ a: 1 }",
    "!x y",
    "!x { a: 1 }",
    "!x [1]",
    "!x { a: !y [!z 1] }",
    "99999999999999999999",
    "!x -99999999999999999999",
];

/// Each choice of the file, `?` in its place, and the word its default is written as.
const CHOICES: &[(&str, &str)] = &[
    ("loudness: ?", "smart"),
    ("output: { layout: ? }", "stereo"),
    ("output: { sharing: ? }", "shared"),
    ("output: { rates: ? }", "follow"),
    ("dsp: { crossfeed: ? }", "off"),
    ("dsp: { hearing: ? }", "speakers"),
    ("dsp: { magic: { variant: ? } }", "~"),
    ("dsp: { upmix: { layout: ? } }", "stereo"),
    ("dsp: { upmix: { method: ? } }", "spectral"),
    (
        "dsp: { eq: { bands: [{ kind: ?, hz: 100.0, gain-db: 2.0, q: 1.0 }] } }",
        "peak",
    ),
    ("mix: { mode: ? }", "smart"),
    ("mix: { audiomuse: ? }", "ask"),
    ("mix: { style: { mid-dip: ? } }", "incoming"),
    ("mix: { style: { high-swap: ? } }", "on"),
    ("mix: { style: { phrases: ? } }", "follow"),
    ("mix: { style: { bars: ? } }", "auto"),
    ("mix: { style: { key-rule: ? } }", "ignore"),
    ("transcode: { format: ? }", "original"),
    ("haptics: { prefs: { follow: ? } }", "level"),
    (
        "haptics: { prefs: { devices: { toy: { follow: ? } } } }",
        "~",
    ),
    ("dj: ?", "off"),
    ("dj-mode: ?", "discover"),
    ("theme: ?", "{}"),
    ("theme: { brightness: ? }", "dark"),
    ("theme: { from: ? }", "chosen"),
];

#[test]
fn a_choice_of_any_shape_reads_as_the_default() {
    let read = |yaml: &str| {
        serde_norway::from_str::<Settings>(&format!("{yaml}\nnotify: false\n"))
            .map_err(|why| why.to_string())
    };

    let mut wrong = Vec::new();
    for (field, usual) in CHOICES {
        let expected = read(&field.replace('?', usual)).expect("the default");
        for shape in SHAPES {
            // A whole number is a length of the mix.
            if field.contains("bars") && *shape == "5" {
                continue;
            }
            let yaml = field.replace('?', shape);
            if read(&yaml).as_ref() != Ok(&expected) {
                wrong.push(yaml);
            }
        }
    }
    // A colour is a word of the window's: any other shape is none.
    for field in ["theme: { accent: ? }", "theme: { tone: ? }"] {
        let expected = read(&field.replace('?', "~")).expect("the default");
        for shape in &SHAPES[1..] {
            let yaml = field.replace('?', shape);
            if read(&yaml).as_ref() != Ok(&expected) {
                wrong.push(yaml);
            }
        }
    }
    // The one choice with a number.
    for shape in [
        "-8",
        "8.5",
        "[4, 8]",
        "!fixed 8.5",
        "!fixed { min: 4 }",
        "!fixed -1",
    ] {
        let yaml = format!("mix: {{ style: {{ bars: {shape} }} }}");
        if read(&yaml).map(|read| read.mix.style) != Ok(Default::default()) {
            wrong.push(yaml);
        }
    }

    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// One line, and nothing of what the file says: it may be private.
#[test]
fn a_value_left_aside_is_logged_without_its_words() {
    crate::testlog::listen();
    serde_norway::from_str::<Settings>("loudness: hunter2\n").unwrap();

    let warned = crate::testlog::warnings();
    assert_eq!(
        warned,
        ["unknown value for a setting or a queue: left aside"]
    );
}

/// The XDG rules ignore relative values; klang removes old files in these folders.
#[test]
fn a_relative_folder_variable_counts_as_unset() {
    let cache = |set: Option<&str>| under(set.map(Into::into), "/home/ada".into(), ".cache");

    assert_eq!(cache(Some("")), Path::new("/home/ada/.cache/klang"));
    assert_eq!(cache(Some("cache")), Path::new("/home/ada/.cache/klang"));
    assert_eq!(cache(None), Path::new("/home/ada/.cache/klang"));
    assert_eq!(cache(Some("/tmp/c")), Path::new("/tmp/c/klang"));
}

/// A log line with `{:?}` must not carry them.
#[test]
fn debug_shows_no_secret() {
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.audiomuse.token = "t0ken".into();

    let shown = format!("{settings:?}");
    assert!(
        !shown.contains("hunter2") && !shown.contains("t0ken"),
        "{shown}"
    );
    assert!(shown.contains("***"), "{shown}");
}

mod owner;
mod unknown;

/// The player switches the sound while a single setting is written: neither is lost.
#[test]
fn a_change_and_a_switch_of_the_sound_both_hold() {
    let cell = SettingsCell::default();
    let other = cell.clone();
    let switch = cell.change(|settings| {
        let switch = std::thread::spawn(move || other.edit(|s| s.dsp.preamp_db = -6.0));
        std::thread::sleep(std::time::Duration::from_millis(200));
        settings.output.volume = 0.5;
        switch
    });
    switch.join().unwrap();
    assert_eq!(cell.get().output.volume, 0.5);
    assert_eq!(cell.get().dsp.preamp_db, -6.0);
}

/// What is saved is kept for the device it belongs to, without a second save.
#[test]
fn a_save_keeps_the_sound_under_its_device() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let mut settings = Settings {
        eq_device: Some("sink:example".into()),
        ..Settings::default()
    };
    settings.dsp.preamp_db = -3.0;
    settings.save(&file, KeyStore::Memory).unwrap();
    let read = Settings::load(&file, KeyStore::Memory).unwrap();
    assert_eq!(read.device_eqs["sink:example"].preamp_db, -3.0);
}

#[test]
fn frame_rate_is_sixty_unless_the_file_says_otherwise() {
    let (_dir, file) = file();
    let rate = |yaml: &str| {
        std::fs::write(&file, yaml).unwrap();
        let loaded = Settings::load(&file, KeyStore::Memory).unwrap();
        serde_json::to_value(loaded).unwrap()["frame-rate"].clone()
    };

    // A file from before the value; a word or a number a person typed; anything else.
    assert_eq!(rate("notify: false\n"), "60");
    for said in ["30", "'30'"] {
        assert_eq!(rate(&format!("frame-rate: {said}\n")), "30", "{said}");
    }
    assert_eq!(rate("frame-rate: 120\n"), "120");
    assert_eq!(rate("frame-rate: screen\n"), "screen");
    for said in ["59", "often", "[30]", "~"] {
        assert_eq!(rate(&format!("frame-rate: {said}\n")), "60", "{said}");
    }
}
