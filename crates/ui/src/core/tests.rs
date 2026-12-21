use super::scene::{place, strip};
use super::settings::apply;
use super::*;
use klang_player::{Ending, Place, Position};

mod find;
#[cfg(feature = "demo")]
mod lyrics;
#[cfg(feature = "demo")]
mod marks;

#[test]
fn a_setting_changed_keeps_the_secrets() {
    let mut settings = Settings::default();
    settings.navidrome.password = "hunter2".into();
    settings.audiomuse.token = "t0ken".into();
    let changed = apply(&settings, "output.volume", "0.5").unwrap();
    assert_eq!(changed.output.volume, 0.5);
    assert_eq!(changed.navidrome.password, "hunter2");
    assert_eq!(changed.audiomuse.token, "t0ken");
}

#[test]
fn the_password_is_set_like_any_setting() {
    let changed = apply(&Settings::default(), "navidrome.password", "\"hunter2\"").unwrap();
    assert_eq!(changed.navidrome.password, "hunter2");
    let changed = apply(&changed, "audiomuse.token", "\"t0ken\"").unwrap();
    assert_eq!(changed.audiomuse.token, "t0ken");
}

#[test]
fn a_part_left_bare_is_a_looping_flat_voice_at_full_level() {
    let bare = part(Song::default(), &json!({"id": "a"}));
    assert_eq!(bare.gain, 1.0);
    assert_eq!(bare.ending, Ending::Loop);
    assert_eq!(bare.place, Place::Flat);
}

#[test]
fn a_part_reads_its_place_and_strip() {
    let part = json!({"place": {"x": 1.5, "y": -2}, "strip": {"bass": 3, "lowpass": 800}});
    let at = Position {
        x: 1.5,
        y: -2.0,
        z: 0.0,
    };
    assert_eq!(place(&part["place"]), Place::At(at));
    let strip = strip(&part["strip"]);
    assert_eq!((strip.bass_db, strip.lowpass_hz), (3.0, Some(800.0)));
    assert_eq!(strip.highpass_hz, None);
    assert_eq!(place(&json!({})["place"]), Place::Flat);
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-core-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_broken_settings_file_is_reported_and_never_overwritten() {
    let dir = temp_dir("broken");
    let file = dir.join("settings.yaml");
    let broken = "navidrome: {url: http://x, password: hunter2\noutput: [";
    std::fs::write(&file, broken).unwrap();

    let mut core = Core::at(file.clone(), KeyStore::Memory);
    let reported = core.poll().into_iter().find_map(|update| match update {
        Update::Trouble(why) => Some(why),
        _ => None,
    });
    let saved = core.set_setting("output.volume", "0.5");
    let after = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_dir_all(dir);

    let why = reported.expect("no trouble reported for a broken settings file");
    assert!(!why.contains("hunter2"), "secret in: {why}");
    assert!(saved.is_err());
    assert_eq!(after, broken);
}

#[test]
fn a_missing_settings_file_is_fine_and_gets_written() {
    let dir = temp_dir("missing");
    let file = dir.join("settings.yaml");

    let mut core = Core::at(file.clone(), KeyStore::Memory);
    let trouble = core
        .poll()
        .into_iter()
        .any(|update| matches!(update, Update::Trouble(_)));
    let saved = core.set_setting("output.volume", "0.5");
    let exists = file.exists();
    let _ = std::fs::remove_dir_all(dir);

    assert!(!trouble);
    assert_eq!(saved, Ok(()));
    assert!(exists);
}

/// Keys the pages pass to `setSetting`, read from their QML.
fn page_keys() -> Vec<String> {
    const PAGES: [&str; 2] = [
        include_str!("../../qml/SettingsPage.qml"),
        include_str!("../../qml/ModePage.qml"),
    ];
    const CALLS: [&str; 3] = ["page.set(\"", "page.get(\"", "setSetting(\""];

    let mut keys = Vec::new();
    for text in PAGES {
        for call in CALLS {
            for part in text.split(call).skip(1) {
                let key = part.split('"').next().unwrap_or_default();
                keys.push(key.to_string());
            }
        }
    }
    keys.sort();
    keys.dedup();
    keys
}

#[test]
fn every_key_of_the_pages_is_a_setting() {
    let dir = temp_dir("keys");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let keys = page_keys();
    assert!(keys.len() > 15, "found only {keys:?}");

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
    let _ = std::fs::remove_dir_all(dir);

    assert!(missing.is_empty(), "no such setting: {missing:?}");
}

/// An album far down the library is found by its id, not by a page of the list.
#[cfg(feature = "demo")]
#[test]
fn an_album_is_loaded_by_its_id() {
    let dir = temp_dir("album");
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
    let library = Library::demo(&world, &dir).unwrap();

    const PAGE: usize = 3;
    let by_name = library
        .albums(AlbumOrder::AlphabeticalByName, usize::MAX, 0)
        .unwrap();
    assert!(by_name.len() > PAGE, "demo world too small");
    let last = by_name.last().unwrap().id.clone();
    let page = library.shelf(AlbumOrder::AlphabeticalByName, PAGE).unwrap();
    assert!(page.iter().all(|(album, _)| album.id != last));

    let loaded = album_by_id(&library, &last);
    let _ = std::fs::remove_dir_all(dir);

    let Loaded::Shelf(Ok(shelf)) = loaded else {
        panic!("album not loaded");
    };
    assert_eq!(shelf.len(), 1);
    assert_eq!(shelf[0].0.id, last);
    assert!(!shelf[0].1.is_empty());
}

#[cfg(feature = "demo")]
#[test]
fn an_unknown_album_loads_as_an_empty_shelf() {
    let dir = temp_dir("album-gone");
    let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/world.json");
    let library = Library::demo(&world, &dir).unwrap();

    let loaded = album_by_id(&library, "no-such-album");
    let _ = std::fs::remove_dir_all(dir);

    let Loaded::Shelf(Ok(shelf)) = loaded else {
        panic!("a missing album must load as an empty shelf");
    };
    assert!(shelf.is_empty());
}

/// A load asked for before the player is open is answered once it opens.
#[cfg(feature = "demo")]
#[test]
fn a_load_waits_for_the_player() {
    const TIMEOUT: Duration = Duration::from_secs(30);
    let dir = temp_dir("waits");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.load_catalog(1);
    assert!(!core.poll().iter().any(|u| matches!(u, Update::Catalog(_))));

    core.connect();
    let start = Instant::now();
    let mut answered = false;
    while !answered && start.elapsed() < TIMEOUT {
        answered = core.poll().iter().any(|u| matches!(u, Update::Catalog(_)));
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = std::fs::remove_dir_all(dir);
    assert!(answered, "the catalog never came");
}

/// Every player a test opens plays into the silent device, also where the test does not
/// say so: nobody hears a test run on the machine's sound card.
#[cfg(feature = "demo")]
#[test]
fn a_test_never_plays_on_the_sound_card() {
    const TIMEOUT: Duration = Duration::from_secs(30);
    let dir = temp_dir("sound-card");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.load_catalog(1);
    core.connect();
    let start = Instant::now();
    let mut open = false;
    while !open && start.elapsed() < TIMEOUT {
        open = core.poll().iter().any(|u| matches!(u, Update::Catalog(_)));
        std::thread::sleep(Duration::from_millis(20));
    }
    let device = core.settings.get().output.device;
    let _ = std::fs::remove_dir_all(dir);

    assert!(open, "the player never opened");
    assert_eq!(device.as_deref(), Some(SILENT));
}

/// Servers that do not answer are named where every mode shows trouble, not only in the
/// settings: a mode waiting for its load would otherwise say "loading" without a reason.
#[test]
fn servers_not_answering_are_trouble() {
    let dir = temp_dir("unanswered");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);
    let _ = std::fs::remove_dir_all(dir);

    assert!(updates.iter().any(|u| matches!(u, Update::Trouble(_))));
}

/// Of two loads of one kind asked for before the player opened, only the newer runs: the
/// mode left behind does not get its answer to the mode now open.
#[cfg(feature = "demo")]
#[test]
fn only_the_newest_waiting_load_of_a_kind_runs() {
    const TIMEOUT: Duration = Duration::from_secs(30);
    let dir = temp_dir("newest");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.load_catalog(1);
    core.load_catalog(2);

    core.connect();
    let start = Instant::now();
    let mut catalogs = Vec::new();
    while start.elapsed() < TIMEOUT && catalogs.is_empty() {
        catalogs.extend(core.poll().into_iter().filter_map(|u| match u {
            Update::Catalog(json) => Some(json),
            _ => None,
        }));
        std::thread::sleep(Duration::from_millis(20));
    }
    // A second answer, if any, would come right after the first.
    std::thread::sleep(Duration::from_millis(500));
    catalogs.extend(core.poll().into_iter().filter_map(|u| match u {
        Update::Catalog(json) => Some(json),
        _ => None,
    }));
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(catalogs.len(), 1, "both waiting loads ran");
    let songs: Vec<Value> = serde_json::from_str(&catalogs[0]).unwrap();
    assert_eq!(songs.len(), 2, "the older load answered");
}

/// A Navidrome not set up is not one that does not answer.
#[test]
fn a_navidrome_not_set_up_is_named_as_such() {
    let dir = temp_dir("not-set-up");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let checks = Checks {
        navidrome: Check::Off,
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);
    let _ = std::fs::remove_dir_all(dir);

    let said: Vec<&String> = updates
        .iter()
        .filter_map(|u| match u {
            Update::Trouble(why) => Some(why),
            _ => None,
        })
        .collect();
    assert_eq!(said, [&NO_NAVIDROME_SET_UP.to_string()]);
}

/// A settings file that could not be read keeps its own message: it is why Navidrome is
/// missing.
#[test]
fn an_unreadable_settings_file_keeps_its_message() {
    let dir = temp_dir("unreadable-trouble");
    let file = dir.join("settings.yaml");
    std::fs::write(&file, "navidrome: [not, a, map").unwrap();
    let mut core = Core::at(file, KeyStore::Memory);
    silence(&core);
    let checks = Checks {
        navidrome: Check::Off,
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);
    let _ = std::fs::remove_dir_all(dir);

    assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));
}

/// The output that plays to nowhere.
const SILENT: &str = "alsa:null";

/// A player the core opens plays into the silent device: nobody hears a test run, and
/// the test does not depend on the machine's sound card.
fn silence(core: &Core) {
    let mut settings = core.settings.get();
    settings.output.device = Some(SILENT.to_string());
    core.settings.set(settings);
}

/// With Navidrome away the player opens (into the silent device), the settings page reads
/// and writes the one value, and the app is not ready.
#[test]
fn the_settings_stay_editable_while_navidrome_is_away() {
    let dir = temp_dir("not-opened");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    silence(&core);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Missing),
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);
    // Navidrome did not answer: not ready, open player or not.
    let not_ready = updates
        .iter()
        .any(|u| matches!(u, Update::Ready { ready: false, .. }));
    let trouble = updates
        .iter()
        .chain(core.poll().iter())
        .any(|u| matches!(u, Update::Trouble(_)));

    let saved = core.set_setting("output.volume", "0.5");
    let tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
    let _ = std::fs::remove_dir_all(dir);

    assert!(not_ready, "ready while Navidrome does not answer");
    assert!(trouble);
    assert_eq!(saved, Ok(()));
    assert_eq!(tree["output"]["volume"], json!(0.5));
}

/// `ready` means the player is open and Navidrome answered: an open player over a
/// Navidrome that does not answer is not ready, until a check says ok.
#[cfg(feature = "demo")]
#[test]
fn ready_needs_an_open_player_and_an_answering_navidrome() {
    let dir = temp_dir("ready");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    silence(&core);
    let ready = |updates: &[Update]| {
        updates.iter().find_map(|u| match u {
            Update::Ready { ready, .. } => Some(*ready),
            _ => None,
        })
    };

    let down = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let updates = core.checked(down);
    assert!(core.player.is_some(), "the player did not open");
    assert_eq!(ready(&updates), Some(false));

    let up = Checks {
        navidrome: Check::Ok,
        audiomuse: Check::Off,
    };
    let updates = core.checked(up);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(ready(&updates), Some(true));
}

/// The address was changed while the servers were still being checked: the answer of the
/// old check says nothing about the new address.
#[test]
fn a_check_of_an_earlier_start_is_ignored() {
    let dir = temp_dir("old-check");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.checks = 2;
    let down = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let updates = core.take(Arrived::Checked(1, down));
    let _ = std::fs::remove_dir_all(dir);
    assert!(updates.is_empty());
    assert!(core.player.is_none());
}

/// A set through the player is what the app's settings page then reads.
#[cfg(feature = "demo")]
#[test]
fn a_set_through_the_player_reaches_the_settings_page() {
    let dir = temp_dir("one-cell");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    silence(&core);
    core.connect();
    assert!(core.player.is_some(), "the demo player did not open");

    let saved = core.set_setting("output.volume", "0.5");
    let tree: Value = serde_json::from_str(&core.settings_json()).unwrap();
    let held = core.player.as_ref().unwrap().settings().output.volume;
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(saved, Ok(()));
    assert_eq!(tree["output"]["volume"], json!(0.5));
    assert_eq!(held, 0.5);
}

/// QML's word for what follows a list: only "stop" ends the music; any other word goes on,
/// so an old call without the word keeps today's behaviour.
#[test]
fn only_stop_ends_the_music_with_the_list() {
    assert!(matches!(After::parse("stop"), After::Stop));
    assert!(matches!(After::parse("next"), After::Next));
    assert!(matches!(After::parse(""), After::Next));
    assert!(matches!(After::parse("Stop"), After::Next));
}

/// What the loads in `updates` reported.
fn reports(updates: &[Update]) -> Vec<Report> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Loaded(report) => Some(report.clone()),
            _ => None,
        })
        .collect()
}

fn report(id: i32, kind: Kind, outcome: Outcome) -> Report {
    Report {
        ticket: Ticket { id, kind },
        outcome,
    }
}

/// A core with the demo's player open.
#[cfg(feature = "demo")]
fn demo_core(name: &str) -> (Core, PathBuf) {
    let dir = temp_dir(name);
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.connect();
    (core, dir)
}

/// Polls until `count` loads reported (or the time is up); everything that came.
#[cfg(feature = "demo")]
fn poll_reports(core: &mut Core, count: usize) -> Vec<Update> {
    const TIMEOUT: Duration = Duration::from_secs(30);
    let start = Instant::now();
    let mut updates = Vec::new();
    while reports(&updates).len() < count && start.elapsed() < TIMEOUT {
        updates.extend(core.poll());
        std::thread::sleep(Duration::from_millis(20));
    }
    updates
}

#[cfg(feature = "demo")]
#[test]
fn a_load_reports_ok_after_its_data() {
    let (mut core, dir) = demo_core("report-ok");
    let id = core.load_catalog(2);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(reports(&updates), [report(id, Kind::Catalog, Outcome::Ok)]);
    let data = updates
        .iter()
        .position(|u| matches!(u, Update::Catalog(_)))
        .expect("no catalog");
    let said = updates
        .iter()
        .position(|u| matches!(u, Update::Loaded(_)))
        .unwrap();
    assert!(data < said, "reported before the data was set");
}

#[cfg(feature = "demo")]
#[test]
fn a_load_with_nothing_reports_empty() {
    let (mut core, dir) = demo_core("report-empty");
    let id = core.load_sounds(&[]);
    let updates = poll_reports(&mut core, 1);
    let _ = std::fs::remove_dir_all(dir);

    assert_eq!(
        reports(&updates),
        [report(id, Kind::Catalog, Outcome::Empty)]
    );
}

#[test]
fn a_load_that_went_wrong_reports_why() {
    let dir = temp_dir("report-failed");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let ticket = core.book.ticket(Kind::History);
    let updates = core.take(Arrived::Load(
        ticket,
        Loaded::History(Err("no history".into())),
    ));
    let _ = std::fs::remove_dir_all(dir);

    let outcome = Outcome::Failed("no history".into());
    assert_eq!(reports(&updates), [Report { ticket, outcome }]);
}

#[test]
fn a_load_replaced_while_waiting_reports_it() {
    let dir = temp_dir("report-replaced");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let old = core.load_catalog(1);
    core.load_shelf("recent", 1);
    let new = core.load_catalog(2);
    let updates = core.poll();
    let _ = std::fs::remove_dir_all(dir);

    assert_ne!(old, new);
    // Only the catalog was replaced, not the shelf.
    assert_eq!(
        reports(&updates),
        [report(old, Kind::Catalog, Outcome::Replaced)]
    );
}

/// Loads that wait for a player that does not come fail with the reason `trouble` gave, those
/// already waiting and those asked for later.
#[test]
fn loads_fail_when_the_player_never_opens() {
    let dir = temp_dir("report-never");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let catalog = core.load_catalog(1);
    let shelf = core.load_shelf("recent", 1);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let mut updates = core.checked(checks);
    let later = core.load_history();
    updates.extend(core.poll());
    let _ = std::fs::remove_dir_all(dir);

    let failed = Outcome::Failed(NO_NAVIDROME.into());
    assert_eq!(
        reports(&updates),
        [
            report(catalog, Kind::Catalog, failed.clone()),
            report(shelf, Kind::Shelf, failed.clone()),
            report(later, Kind::History, failed),
        ]
    );
}

/// A load failed because no player opened runs once one does (the server set up later), and
/// reports again: the mode's page shows the data without asking anew.
#[cfg(feature = "demo")]
#[test]
fn a_failed_load_runs_when_a_player_opens_later() {
    let dir = temp_dir("report-later");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    let early = core.load_catalog(2);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let mut updates = core.checked(checks);
    let late = core.load_shelf("recent", 1);
    updates.extend(core.poll());
    core.origin = Origin::Demo;
    core.connect();
    let opened = poll_reports(&mut core, 2);
    let _ = std::fs::remove_dir_all(dir);

    let failed = Outcome::Failed(NO_NAVIDROME.into());
    assert_eq!(
        reports(&updates),
        [
            report(early, Kind::Catalog, failed.clone()),
            report(late, Kind::Shelf, failed)
        ]
    );
    let mut again: Vec<i32> = reports(&opened).iter().map(|r| r.ticket.id).collect();
    again.sort();
    assert_eq!(again, [early, late], "{:?}", reports(&opened));
}

#[test]
fn an_unreadable_settings_file_is_the_reason_loads_fail() {
    let dir = temp_dir("report-unreadable");
    let file = dir.join("settings.yaml");
    std::fs::write(&file, "navidrome: [not, a, map").unwrap();
    let mut core = Core::at(file, KeyStore::Memory);
    let id = core.load_catalog(1);
    let checks = Checks {
        navidrome: Check::Off,
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);
    let _ = std::fs::remove_dir_all(dir);

    let reported = reports(&updates);
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported[0].ticket.id, id);
    let why = reported[0].outcome.reason();
    assert!(why.starts_with("Settings file not read"), "{why}");
}

/// Another kind's load ending does not report this one; each reports itself once.
#[cfg(feature = "demo")]
#[test]
fn each_load_reports_only_itself() {
    let (mut core, dir) = demo_core("report-own");
    let catalog = core.load_catalog(2);
    let shelf = core.load_shelf("recent", 1);
    let history = core.load_history();
    let updates = poll_reports(&mut core, 3);
    let _ = std::fs::remove_dir_all(dir);

    let mut got: Vec<(i32, Kind)> = reports(&updates)
        .iter()
        .map(|r| (r.ticket.id, r.ticket.kind))
        .collect();
    got.sort_by_key(|(id, _)| *id);
    assert_eq!(
        got,
        [
            (catalog, Kind::Catalog),
            (shelf, Kind::Shelf),
            (history, Kind::History)
        ]
    );
}

/// Two loads of one kind in flight: both report, whatever the other does.
#[cfg(feature = "demo")]
#[test]
fn two_loads_of_one_kind_both_report() {
    let (mut core, dir) = demo_core("report-twice");
    let first = core.load_catalog(1);
    let second = core.load_catalog(2);
    let updates = poll_reports(&mut core, 2);
    let _ = std::fs::remove_dir_all(dir);

    let mut ids: Vec<i32> = reports(&updates).iter().map(|r| r.ticket.id).collect();
    ids.sort();
    assert_eq!(ids, [first, second]);
}

/// A page plays a list from its middle; an id the library does not know must not shift
/// the song that plays.
#[cfg(feature = "demo")]
#[test]
fn a_list_played_from_its_middle_reaches_the_page() {
    let (mut core, dir) = demo_core("queue");
    let songs = core.library().unwrap().random(2).unwrap();
    let ids = [&songs[0].id, "nobody-knows-me", &songs[1].id].map(str::to_string);

    core.play_from(&ids, 2, After::Stop);
    let queue = poll_queue(&mut core, 2);
    let entries = queue["entries"].as_array().unwrap();
    assert_eq!(entries[1]["song"]["id"], songs[1].id);
    assert_eq!(queue["playing"], entries[1]["key"]);

    // The song asked for is not there: said, and the queue stays.
    core.play_from(&ids, 1, After::Stop);
    let updates = core.poll();
    let said = |update: &Update| matches!(update, Update::Trouble(why) if !why.is_empty());
    assert!(updates.iter().any(said), "nothing said");

    core.queue_add(&ids[..1], "next");
    let queue = poll_queue(&mut core, 3);
    assert_eq!(queue["entries"][2]["song"]["id"], ids[0]);
    let _ = std::fs::remove_dir_all(dir);
}

/// The app closed and opened again: the page sees the queue waiting, nothing plays.
#[cfg(feature = "demo")]
#[test]
fn the_queue_waits_after_a_restart() {
    let (mut core, dir) = demo_core("keep");
    let file = dir.join("queue.yaml");
    core.queue_file = Some(file.clone());
    core.connect();
    let songs = core.library().unwrap().random(2).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
    core.play_from(&ids, 1, After::Next);
    poll_queue(&mut core, 2);

    core.connect();
    let queue = poll_queue(&mut core, 2);
    assert_eq!(queue["playing"], queue["entries"][1]["key"]);
    assert!(queue["waits"].is_number(), "{queue}");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// What the person left for something else is told to the page, outlives a restart and goes
/// on from its place.
#[cfg(feature = "demo")]
#[test]
fn a_queue_left_can_be_taken_up_after_a_restart() {
    let (mut core, dir) = demo_core("begun");
    core.queue_file = Some(dir.join("queue.yaml"));
    core.connect();
    let songs = core.library().unwrap().random(3).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
    core.play_from(&ids[..2], 0, After::Next);
    let queue = poll_queue(&mut core, 2);
    // Further than its first song: begun.
    let second = queue["entries"][1]["key"].as_u64().unwrap() as u32;
    core.with_player(|player| player.jump(second));
    core.play_from(&ids[2..], 0, After::Next);
    let begun = poll_begun(&mut core);
    assert_eq!(begun[0]["song"]["id"], ids[1]);

    core.connect();
    let begun = poll_begun(&mut core);
    assert_eq!(begun[0]["song"]["id"], ids[1]);
    core.take_up(begun[0]["id"].as_u64().unwrap() as u32);
    let queue = poll_queue(&mut core, 2);
    assert_eq!(queue["playing"], queue["entries"][1]["key"]);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// Polls until a queue is laid aside (a player that opens may tell its empty list first).
#[cfg(feature = "demo")]
fn poll_begun(core: &mut Core) -> serde_json::Value {
    const TIMEOUT: Duration = Duration::from_secs(10);
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        for update in core.poll() {
            if let Update::Begun(json) = update {
                let begun: serde_json::Value = serde_json::from_str(&json).unwrap();
                if !begun.as_array().unwrap().is_empty() {
                    return begun;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("no queue was laid aside");
}

/// Polls until the queue has `count` entries (a player that opens tells its empty one).
#[cfg(feature = "demo")]
fn poll_queue(core: &mut Core, count: usize) -> serde_json::Value {
    const TIMEOUT: Duration = Duration::from_secs(10);
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        for update in core.poll() {
            if let Update::Queue(json) = update {
                let queue: serde_json::Value = serde_json::from_str(&json).unwrap();
                if queue["entries"].as_array().unwrap().len() == count {
                    return queue;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the queue never had {count} entries");
}

/// Asked while the servers are still being checked, the player is not there yet, but that is
/// no failure to report.
#[test]
fn a_list_before_the_player_is_open_is_no_trouble() {
    let dir = temp_dir("early");
    let mut core = Core::at(dir.join("settings.yaml"), KeyStore::Memory);
    core.play_from(&["a".to_string()], 0, After::Next);
    let trouble = core
        .poll()
        .into_iter()
        .any(|update| matches!(update, Update::Trouble(_)));
    let _ = std::fs::remove_dir_all(dir);
    assert!(!trouble);
}

/// `years:1990:1999` is a span; a broken one falls back to the default order.
#[test]
fn an_album_order_may_be_a_span_of_years() {
    assert_eq!(
        album_order("years:1990:1999"),
        AlbumOrder::Years(1990, 1999)
    );
    assert_eq!(album_order("years:x:1999"), AlbumOrder::Frequent);
    assert_eq!(album_order("newest"), AlbumOrder::Newest);
}
