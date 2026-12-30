//! "Connect" reads the settings file and the key store anew. What was changed in the window
//! and not saved wins; address, user and password only together.

use super::*;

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
    assert!(!file(&dir).contains("password"), "{}", file(&dir));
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
    let said = banner(&mut core, Check::Failed(connect::Problem::Missing));
    assert!(said.starts_with("Settings file not read: "), "{said}");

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
