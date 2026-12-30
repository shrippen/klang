//! "Connect" reads the settings file and the key store anew. What was changed in the window
//! and not saved wins; address, user and password only together.

use super::*;
use crate::mpris::Wish;

const URL: &str = "navidrome.url";
const USER: &str = "navidrome.user";
const PASSWORD: &str = "navidrome.password";
const TOKEN: &str = "audiomuse.token";
const VOLUME: &str = "output.volume";

const AT_9: &str = "navidrome: {url: \"http://127.0.0.1:9\", user: mira}\n";

/// A settings folder whose key store holds a password and a token, and the core that
/// starts over `text` there with `store` answering.
fn started(text: &str, store: KeyStore) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let mut before = Core::at(file.clone(), KeyStore::Memory);
    before.set_setting(PASSWORD, "\"kept\"").unwrap();
    before.set_setting(TOKEN, "\"ticket\"").unwrap();
    std::fs::write(&file, text).unwrap();
    (dir, Core::at(file, store))
}

fn write(dir: &tempfile::TempDir, text: &str) {
    std::fs::write(dir.path().join("settings.yaml"), text).unwrap();
}

fn file(dir: &tempfile::TempDir) -> String {
    std::fs::read_to_string(dir.path().join("settings.yaml")).unwrap()
}

/// Address, user, password and token.
fn signs_in(core: &Core) -> [String; 4] {
    let settings = core.settings.get();
    let (navidrome, audiomuse) = (settings.navidrome, settings.audiomuse);
    [
        navidrome.url,
        navidrome.user,
        navidrome.password,
        audiomuse.token,
    ]
}

/// The same of a `klangd` started now.
fn next_start(dir: &tempfile::TempDir) -> [String; 4] {
    let file = dir.path().join("settings.yaml");
    signs_in(&Core::at(file, KeyStore::Memory))
}

/// The settings the window was told last.
fn told(core: &mut Core) -> Value {
    let wanted = klang_wire::Property::Player(Live::Settings);
    let updates = core.poll();
    let json = updates.iter().rev().find_map(|u| value_of(u, wanted));
    serde_json::from_str(json.expect("no settings told")).unwrap()
}

/// What the window's banner says after the checks: the last one told.
fn banner(core: &mut Core, navidrome: Check) -> String {
    let mut updates = core.poll();
    updates.extend(core.checked(Checks {
        navidrome,
        audiomuse: Check::Off,
    }));
    let said = updates.into_iter().rev().find_map(|update| match update {
        Update::Trouble(why) => Some(why),
        _ => None,
    });
    said.unwrap_or_default()
}

#[test]
fn an_opened_key_store_is_read_and_the_window_told() {
    let (_dir, mut core) = started(AT_9, KeyStore::Closed);
    core.poll();
    core.key_store = KeyStore::Memory;

    core.reconnect();

    assert_eq!(
        signs_in(&core),
        ["http://127.0.0.1:9", "mira", "kept", "ticket"]
    );
    let told = told(&mut core);
    assert_eq!(told["navidrome"]["password"], "kept");
    assert_eq!(told["audiomuse"]["token"], "ticket");
    assert!(!core.keyless);
}

/// Fields left empty while the store was shut delete nothing in it.
#[test]
fn empty_fields_delete_no_secret() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    assert!(core.set_setting(PASSWORD, "\"x\"").is_err());
    core.set_setting(PASSWORD, "\"\"").unwrap();
    core.set_setting(TOKEN, "\"\"").unwrap();
    core.key_store = KeyStore::Memory;

    core.reconnect();
    core.set_setting(VOLUME, "0.5").unwrap();

    let kept = ["http://127.0.0.1:9", "mira", "kept", "ticket"];
    assert_eq!(signs_in(&core), kept);
    assert_eq!(next_start(&dir), kept);
}

/// Typed while the store was shut: "Connect" stores them, the token as the password.
#[test]
fn secrets_typed_are_stored_once_the_store_opens() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    assert!(core.set_setting(TOKEN, "\"tok\"").is_err());
    core.key_store = KeyStore::Memory;

    core.reconnect();

    let typed = ["http://127.0.0.1:9", "mira", "new", "tok"];
    assert_eq!(signs_in(&core), typed);
    assert_eq!(next_start(&dir), typed);
}

/// One typed, the other not: the store's stands beside it.
#[test]
fn a_typed_token_leaves_the_kept_password() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    assert!(core.set_setting(TOKEN, "\"tok\"").is_err());
    core.key_store = KeyStore::Memory;

    core.reconnect();

    let both = ["http://127.0.0.1:9", "mira", "kept", "tok"];
    assert_eq!(signs_in(&core), both);
    assert_eq!(next_start(&dir), both);
}

/// The window's server and the file's are two: the one typed goes as a whole.
#[test]
fn a_typed_password_never_meets_another_address() {
    const HELD: &str = "navidrome: {url: \"http://127.0.0.1:9\", user: mira, password: old}\n";
    let (dir, mut core) = started(HELD, KeyStore::Closed);
    assert!(core.set_setting(URL, "\"http://127.0.0.1:10\"").is_err());
    assert!(core.set_setting(USER, "\"juno\"").is_err());
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    core.key_store = KeyStore::Memory;

    core.reconnect();

    let typed = ["http://127.0.0.1:10", "juno", "new", "ticket"];
    assert_eq!(signs_in(&core), typed);
    assert_eq!(next_start(&dir), typed);
    assert!(!file(&dir).contains("password: "), "{}", file(&dir));
}

/// The password was typed beside the address the window showed. The file has another one by
/// now: that one does not get it.
#[test]
fn a_password_typed_for_the_shown_address_stays_with_it() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    write(
        &dir,
        "navidrome: {url: \"http://127.0.0.1:10\", user: juno}\n",
    );
    core.key_store = KeyStore::Memory;

    core.reconnect();

    assert_eq!(signs_in(&core)[..3], ["http://127.0.0.1:9", "mira", "new"]);
}

/// Beside a file not read the window shows no address: a password typed there is for none.
#[test]
fn a_password_typed_for_no_address_is_dropped() {
    let (dir, mut core) = started("notify: maybe\n", KeyStore::Memory);
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    assert!(core.set_setting(TOKEN, "\"tok\"").is_err());
    write(
        &dir,
        &format!("{AT_9}audiomuse: {{url: \"http://127.0.0.1:8\"}}\n"),
    );

    core.reconnect();

    let kept = ["http://127.0.0.1:9", "mira", "kept", "ticket"];
    assert_eq!(signs_in(&core), kept);
    assert_eq!(next_start(&dir), kept);
}

/// A repaired file holds; what was changed meanwhile is laid over it and saved.
#[test]
fn a_repaired_file_is_read_and_what_was_changed_saved() {
    let (dir, mut core) = started("notify: maybe\n", KeyStore::Memory);
    assert!(core.set_setting(VOLUME, "0.25").is_err());
    assert!(core.set_setting("ambience", "false").is_err());
    write(&dir, &format!("{AT_9}notify: false\n"));

    core.reconnect();

    let settings = core.settings.get();
    assert!(!settings.notify, "the file's");
    assert_eq!(settings.output.volume, 0.25);
    assert!(!settings.ambience);
    assert!(file(&dir).contains("volume: 0.25"), "{}", file(&dir));
    core.set_setting(VOLUME, "0.5").unwrap();
    assert!(file(&dir).contains("volume: 0.5"), "{}", file(&dir));
}

/// Edited by hand while klang runs: the file's values hold, also what klang does not know.
#[test]
fn a_file_edited_by_hand_holds() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    core.set_setting(VOLUME, "0.25").unwrap();
    write(&dir, &format!("{AT_9}output: {{volume: 0.75}}\nlater: 1\n"));

    core.reconnect();

    assert_eq!(core.settings.get().output.volume, 0.75);
    core.set_setting("notify", "false").unwrap();
    assert!(file(&dir).contains("later: 1"), "{}", file(&dir));
}

/// Broken by hand meanwhile: the settings stand as they were, and nothing is written.
#[test]
fn a_file_broken_meanwhile_costs_no_settings() {
    const BROKEN: &str = "notify: maybe\n";
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    write(&dir, BROKEN);

    core.reconnect();

    assert_eq!(signs_in(&core)[2], "kept");
    assert!(matches!(core.file, SettingsFile::Unread(_)));
    assert!(core.set_setting(VOLUME, "0.5").is_err());
    assert_eq!(file(&dir), BROKEN);
}

/// Message and state follow the file while still no store answers.
#[test]
fn the_state_follows_the_file_without_a_store() {
    const HELD: &str = "navidrome: {url: \"http://127.0.0.1:9\", user: mira, password: pw}\n";
    let (dir, mut core) = started(HELD, KeyStore::Closed);
    assert!(core.file == SettingsFile::Held);

    write(&dir, AT_9);
    core.reconnect();
    assert!(core.file == SettingsFile::Read);
    assert!(core.keyless);
    let refused = Check::Failed(connect::Problem::Rejected);
    assert_eq!(signs_in(&core)[2], "pw", "typed for this server");
    banner(&mut core, refused);

    write(&dir, "notify: maybe\n");
    core.reconnect();
    assert!(matches!(core.file, SettingsFile::Unread(_)));

    write(&dir, HELD);
    core.reconnect();
    assert!(core.file == SettingsFile::Held);
}

/// The store shut since the start: the password known for this server still signs in, and
/// another server does not get it.
#[test]
fn a_store_shut_later_costs_no_password() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    core.key_store = KeyStore::Closed;
    core.reconnect();
    assert_eq!(signs_in(&core)[2..], ["kept", "ticket"]);

    write(
        &dir,
        "navidrome: {url: \"http://127.0.0.1:10\", user: mira}\n",
    );
    core.reconnect();
    assert_eq!(signs_in(&core)[2..], ["", "ticket"]);
    core.key_store = KeyStore::Memory;
    core.set_setting(VOLUME, "0.5").unwrap();
    assert_eq!(next_start(&dir)[2..], ["kept", "ticket"]);
}

/// A save that fails at "Connect" is said, whatever the server answers.
#[test]
fn a_failed_save_is_said() {
    for navidrome in [Check::Ok, Check::Failed(connect::Problem::Unreachable)] {
        let (_dir, mut core) = started(AT_9, KeyStore::Closed);
        assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
        core.reconnect();
        assert_eq!(banner(&mut core, navidrome), NO_KEY_STORE);
        assert_eq!(signs_in(&core)[2], "new");
    }
}

/// A password that is not stored stays said through every other change, until it is.
#[test]
fn an_unsaved_password_is_not_forgotten_over_the_volume() {
    let (_dir, mut core) = started(AT_9, KeyStore::Closed);
    core.checked(Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    });
    let said = core.change(PASSWORD, "\"new\"");
    assert_eq!(said, Some(Update::Trouble(NO_KEY_STORE.into())));
    assert_eq!(core.change(VOLUME, "0.5"), None);

    core.key_store = KeyStore::Memory;
    let over = Some(Update::Trouble(NO_NAVIDROME.into()));
    assert_eq!(core.change(VOLUME, "0.6"), over);
}

/// The no to Radio Browser written into the file counts as one said in the window.
#[test]
fn a_consent_taken_back_in_the_file_counts() {
    let (dir, mut core) = started(&format!("{AT_9}radio-browser: true\n"), KeyStore::Memory);
    assert!(core.settings.get().radio_browser);
    write(&dir, AT_9);

    core.reconnect();

    assert!(!core.settings.get().radio_browser);
}

/// An address set while the password field was empty: what is stored was for another server
/// and does not go to this one, at "Connect" as at the next start; it stays stored.
#[test]
fn a_new_address_never_gets_the_stored_password() {
    let ways = [
        ("notify: maybe\n", KeyStore::Memory),
        (AT_9, KeyStore::Closed),
    ];
    for (text, store) in ways {
        let (dir, mut core) = started(text, store);
        let _ = core.set_setting(URL, "\"http://127.0.0.1:10\"");
        write_if_broken(&dir, text);
        core.key_store = KeyStore::Memory;

        core.reconnect();
        core.set_setting(VOLUME, "0.5").unwrap();

        assert_eq!(signs_in(&core)[0], "http://127.0.0.1:10");
        assert_eq!(signs_in(&core)[2], "", "{text}");
        assert_eq!(next_start(&dir)[2], "", "{text}");

        // The old address again: its password was never lost.
        core.set_setting(URL, "\"http://127.0.0.1:9\"").unwrap();
        core.set_setting(USER, "\"mira\"").unwrap();
        assert_eq!(next_start(&dir)[2], "kept", "{text}");
    }
}

fn write_if_broken(dir: &tempfile::TempDir, text: &str) {
    if text != AT_9 {
        write(dir, AT_9);
    }
}

/// The new address' own password takes the stored one's place.
#[test]
fn the_new_address_password_is_stored() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    core.set_setting(URL, "\"http://127.0.0.1:10\"").unwrap();
    core.key_store = KeyStore::Memory;
    core.reconnect();
    core.set_setting(PASSWORD, "\"kept\"").unwrap();

    let typed = ["http://127.0.0.1:10", "mira", "kept"];
    assert_eq!(signs_in(&core)[..3], typed);
    assert_eq!(next_start(&dir)[..3], typed);
}

#[test]
fn a_new_audiomuse_never_gets_the_stored_token() {
    const HELD: &str = "navidrome: {url: \"http://127.0.0.1:9\", user: mira, password: old}\n\
                        audiomuse: {url: \"http://127.0.0.1:8\"}\n";
    let (dir, mut core) = started(HELD, KeyStore::Closed);
    assert!(
        core.set_setting("audiomuse.url", "\"http://127.0.0.1:7\"")
            .is_err()
    );
    core.key_store = KeyStore::Memory;

    core.reconnect();

    let audiomuse = core.settings.get().audiomuse;
    assert_eq!(audiomuse.url, "http://127.0.0.1:7");
    assert_eq!(audiomuse.token, "");
    assert_eq!(next_start(&dir)[3], "");
}

/// One address, two users: a password is one user's.
#[test]
fn a_typed_password_never_meets_another_user() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    write(&dir, &AT_9.replace("mira", "juno"));
    core.key_store = KeyStore::Memory;

    core.reconnect();

    let typed = ["http://127.0.0.1:9", "mira", "new"];
    assert_eq!(signs_in(&core)[..3], typed);
    assert_eq!(next_start(&dir)[..3], typed);
}

/// Emptied is changed too: AudioMuse-AI is switched off so.
#[test]
fn an_emptied_address_stays_empty() {
    const HELD: &str = "navidrome: {url: \"http://127.0.0.1:9\", user: mira, password: old}\n\
                        audiomuse: {url: \"http://127.0.0.1:8\"}\n";
    let (_dir, mut core) = started(HELD, KeyStore::Closed);
    assert!(core.set_setting("audiomuse.url", "\"\"").is_err());
    core.key_store = KeyStore::Memory;

    core.reconnect();

    assert_eq!(core.settings.get().audiomuse.url, "");
}

/// The fields show what was read even where the value reads as before: the count says so.
#[test]
fn the_window_hears_that_it_was_read() {
    let (_dir, mut core) = started(AT_9, KeyStore::Memory);
    let before = told_of(&core);
    core.reconnect();
    assert_ne!(told(&mut core)["read"], before["read"]);
}

fn told_of(core: &Core) -> Value {
    serde_json::from_str(&core.settings_json()).unwrap()
}

/// The key store may ask the person first. Meanwhile the window sees "checking", another
/// "Connect" asks no second time, and what is set waits for what is read.
#[test]
fn what_is_set_while_it_reads_is_kept() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    write(&dir, &format!("{AT_9}notify: false\n"));
    let found = settings::read_settings(&dir.path().join("settings.yaml"), KeyStore::Memory);
    // As `reconnect` leaves it while the key store asks.
    core.reading = true;
    core.poll();
    core.reconnect();
    assert!(core.poll().is_empty());
    assert_eq!(core.change(VOLUME, "0.25"), None);
    assert!(!file(&dir).contains("0.25"));

    core.read_anew(found);

    let settings = core.settings.get();
    assert_eq!((settings.output.volume, settings.notify), (0.25, false));
    assert!(file(&dir).contains("volume: 0.25"), "{}", file(&dir));
}

/// The media keys' volume saves as any change: a password it stores with it is stored.
#[test]
fn the_volume_of_the_bus_takes_the_message_away() {
    let (_dir, mut core) = started(AT_9, KeyStore::Closed);
    core.checked(Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    });
    core.change(PASSWORD, "\"new\"");
    core.key_store = KeyStore::Memory;

    core.grant(&Wish::Volume(0.5));

    let over = Update::Trouble(NO_NAVIDROME.into());
    assert!(core.poll().contains(&over));
}

/// Broken only later: the address is known, so the server is the reason.
#[test]
fn a_known_server_away_is_said_beside_a_broken_file() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    write(&dir, "notify: maybe\n");
    core.reconnect();
    let away = Check::Failed(connect::Problem::Unreachable);
    assert_eq!(banner(&mut core, away), NO_NAVIDROME);
}

/// The store shuts while klang runs, which it learns only by a save. A new address then
/// never gets the stored password: not at the next start, not at "Connect".
#[test]
fn a_store_shut_unnoticed_gives_no_password_away() {
    let moved = || {
        let (dir, mut core) = started(AT_9, KeyStore::Memory);
        core.key_store = KeyStore::Closed;
        core.change(URL, "\"http://127.0.0.1:10\"");
        core.change(PASSWORD, "\"new\"");
        (dir, core)
    };
    let empty = ["http://127.0.0.1:10", "mira", ""];

    let (dir, mut core) = moved();
    assert_eq!(next_start(&dir)[..3], empty);
    core.reconnect();
    assert_eq!(next_start(&dir)[..3], empty);

    let (dir, mut core) = moved();
    core.change(PASSWORD, "\"\"");
    core.key_store = KeyStore::Memory;
    core.reconnect();
    assert_eq!(signs_in(&core)[..3], empty);
    assert_eq!(next_start(&dir)[..3], empty);
}

/// The store shuts between the reading and the save after it.
#[test]
fn a_store_shut_before_the_save_gives_no_password_away() {
    let (dir, mut core) = started("notify: maybe\n", KeyStore::Memory);
    let _ = core.set_setting(URL, "\"http://127.0.0.1:10\"");
    let _ = core.set_setting(PASSWORD, "\"new\"");
    write(&dir, AT_9);
    let found = settings::read_settings(&dir.path().join("settings.yaml"), KeyStore::Memory);
    core.key_store = KeyStore::Closed;

    core.read_anew(found);

    assert_eq!(signs_in(&core)[2], "new");
    assert_eq!(next_start(&dir)[..3], ["http://127.0.0.1:10", "", ""]);
}

/// Another account set while file and store are read.
#[test]
fn a_new_address_set_while_it_reads_gets_no_password() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    core.reading = true;
    core.change(URL, "\"http://127.0.0.1:10\"");
    let found = settings::read_settings(&dir.path().join("settings.yaml"), KeyStore::Memory);
    core.key_store = KeyStore::Memory;

    core.read_anew(found);

    assert_eq!(signs_in(&core)[2], "");
    assert_eq!(next_start(&dir)[2], "");
}

/// The password shown now signs in at the new address and is not stored for it: said.
#[test]
fn a_password_taken_along_and_not_stored_is_said() {
    let (_dir, mut core) = started(AT_9, KeyStore::Memory);
    core.key_store = KeyStore::Closed;
    let said = core.change(URL, "\"http://127.0.0.1:10\"");
    assert_eq!(said, Some(Update::Trouble(NO_KEY_STORE.into())));
    core.change(VOLUME, "0.5");
    assert_eq!(core.said(), NO_KEY_STORE);
}

/// The store takes the password for the new address: no mark is left.
#[test]
fn an_address_changed_with_an_open_store_is_not_marked() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    core.change(URL, "\"http://127.0.0.1:10\"");
    assert_eq!(core.settings.get().navidrome.password_of, "");
    let moved = ["http://127.0.0.1:10", "mira", "kept"];
    assert_eq!(next_start(&dir)[..3], moved);
}

/// "checking" is told before the answer, also where that is there at once.
#[test]
fn checking_is_told_before_the_answer() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    let found = settings::read_settings(&dir.path().join("settings.yaml"), KeyStore::Memory);
    core.reading = true;
    core.loads.0.send(Arrived::Read(Box::new(found))).unwrap();
    let away = Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    };
    let check = Arrived::Checked(core.checks, away);
    core.loads.0.send(check).unwrap();

    let mut updates = core.poll();
    updates.extend(core.poll());

    let wanted = klang_wire::Property::Player(Live::Connection);
    let last = updates.iter().rev().find_map(|u| value_of(u, wanted));
    let last: Value = serde_json::from_str(last.unwrap()).unwrap();
    assert_eq!(last["navidrome"]["state"], "failed");
}

/// Back at the first account its stored password is known: nothing is unsaved, and an
/// emptied field takes it out of the store.
#[test]
fn back_at_the_old_address_nothing_is_unsaved() {
    let (dir, mut core) = started(AT_9, KeyStore::Memory);
    core.key_store = KeyStore::Closed;
    core.change(URL, "\"http://127.0.0.1:10\"");
    core.change(URL, "\"http://127.0.0.1:9\"");
    assert_eq!(core.said(), "");
    assert_eq!(core.settings.get().navidrome.password_of, "");

    core.key_store = KeyStore::Memory;
    core.change(PASSWORD, "\"\"");
    assert_eq!(next_start(&dir)[2], "");
}

/// The file names another account by now, and the store shuts between reading and saving:
/// the window's account does not get that one's password at the next start.
#[test]
fn an_account_kept_from_the_window_is_marked_until_stored() {
    let (dir, mut core) = started(AT_9, KeyStore::Closed);
    core.change(PASSWORD, "\"new\"");
    write(
        &dir,
        "navidrome: {url: \"http://127.0.0.1:10\", user: juno}\n",
    );
    let found = settings::read_settings(&dir.path().join("settings.yaml"), KeyStore::Memory);

    core.read_anew(found);

    assert_eq!(signs_in(&core)[..3], ["http://127.0.0.1:9", "mira", "new"]);
    assert_eq!(next_start(&dir)[..3], ["http://127.0.0.1:9", "mira", ""]);
}
