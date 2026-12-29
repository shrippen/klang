//! The first start: no server set up, no key store.

use super::*;

/// No address is not an address that does not answer: the window greets, and keeps this
/// sentence off its banner.
#[test]
fn no_address_is_no_server_set_up() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let id = core.load_catalog(1);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Missing),
        audiomuse: Check::Off,
    };
    let updates = core.checked(checks);

    assert!(updates.contains(&Update::Trouble(NO_NAVIDROME_SET_UP.into())));
    let failed = Outcome::Failed(NO_NAVIDROME_SET_UP.into());
    assert_eq!(reports(&updates), [report(id, Kind::Catalog, failed)]);
}

/// Without a key store the file's settings hold, the person reads what is missing, and a
/// password typed reaches no file.
#[test]
fn without_a_key_store_the_file_still_holds() {
    const SAID: &str = "The password needs a key store, such as KWallet or GNOME Keyring; \
        none answers. Unlock it, quit klang (Ctrl+Q) and start it again. A typed password must \
        then be entered again.";
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    std::fs::write(
        &file,
        "navidrome: {url: \"http://music.lan:4533\"}\nnotify: false\n",
    )
    .unwrap();
    let mut core = Core::at(file.clone(), KeyStore::Closed);

    let settings = core.settings.get();
    assert_eq!(settings.navidrome.url, "http://music.lan:4533");
    assert!(!settings.notify);
    assert!(core.poll().contains(&Update::Trouble(SAID.into())));
    let refused = core.set_setting("navidrome.password", "\"hunter2\"");
    assert_eq!(refused, Err(SAID.to_string()));
    assert!(!std::fs::read_to_string(&file).unwrap().contains("hunter2"));
}

/// A first start without a key store: the sentence on the banner is the key store's, and
/// what the window hides does not take its place.
#[test]
fn a_first_start_keeps_the_key_store_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Closed);
    let checks = Checks {
        navidrome: Check::Failed(connect::Problem::Missing),
        audiomuse: Check::Off,
    };
    let mut updates = core.poll();
    updates.extend(core.checked(checks));

    let last = updates.iter().rev().find_map(|update| match update {
        Update::Trouble(why) => Some(why.as_str()),
        _ => None,
    });
    assert_eq!(last, Some(NO_KEY_STORE));
}

/// A core over `text` as its settings file, and what a missing address answers.
fn started(text: &str, store: KeyStore) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.yaml"), text).unwrap();
    let core = Core::at(dir.path().join("settings.yaml"), store);
    (dir, core)
}

fn checked(core: &mut Core, navidrome: connect::Problem) -> Vec<Update> {
    let checks = Checks {
        navidrome: Check::Failed(navidrome),
        audiomuse: Check::Off,
    };
    core.checked(checks)
}

fn connection(updates: &[Update]) -> Value {
    let wanted = klang_wire::Property::Player(klang_wire::Live::Connection);
    let json = updates.iter().rev().find_map(|u| value_of(u, wanted));
    serde_json::from_str(json.expect("no connection told")).unwrap()
}

/// A file that cannot be taken over is no first start: its own state, with the file's path.
#[test]
fn a_file_not_read_is_no_first_start() {
    const TEXT: &str = "navidrome: {url: \"http://music.lan:4533\", user: me}\nnotify: maybe\n";
    let (dir, mut core) = started(TEXT, KeyStore::Memory);
    let told = connection(&checked(&mut core, connect::Problem::Missing));

    assert_eq!(told["navidrome"]["problem"], "unread");
    let path = dir.path().join("settings.yaml");
    assert_eq!(told["file"]["path"], path.display().to_string());
}

/// A password written in the file with no key store to take it: the file holds, the password
/// serves from memory, and nothing is written.
#[test]
fn a_password_in_the_file_stays_there_without_a_key_store() {
    const TEXT: &str = "navidrome: {url: \"http://127.0.0.1:9\", password: hunter2}\n";
    let (dir, mut core) = started(TEXT, KeyStore::Closed);
    let file = dir.path().join("settings.yaml");

    let settings = core.settings.get();
    assert_eq!(settings.navidrome.url, "http://127.0.0.1:9");
    assert_eq!(settings.navidrome.password, "hunter2");
    assert!(core.set_setting("output.volume", "0.5").is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), TEXT);
    let id = core.load_catalog(1);
    let updates = checked(&mut core, connect::Problem::Unreachable);
    let told = connection(&updates);
    assert_eq!(told["file"]["path"], file.display().to_string());

    // The file holds, so the load fails for the server's reason; the banner keeps its own.
    let failed = Outcome::Failed("Navidrome does not answer; see the settings".into());
    assert_eq!(reports(&updates), [report(id, Kind::Catalog, failed)]);
    assert!(!updates.iter().any(|u| matches!(u, Update::Trouble(_))));
}

/// A password the server refuses is not a server that does not answer.
#[test]
fn a_refused_password_is_told_as_one() {
    const TEXT: &str = "navidrome: {url: \"http://127.0.0.1:9\", password: wrong}\n";
    let (_dir, mut core) = started(TEXT, KeyStore::Closed);
    let id = core.load_catalog(1);

    let updates = checked(&mut core, connect::Problem::Rejected);

    let said = "Navidrome refuses the user or password; see the settings";
    assert_eq!(
        reports(&updates),
        [report(id, Kind::Catalog, Outcome::Failed(said.into()))]
    );
}

/// Tabbing through the empty password field types no password.
#[test]
fn an_empty_password_is_none_typed() {
    let (_dir, mut core) = started("{}", KeyStore::Closed);
    core.set_setting("navidrome.password", "\"\"").unwrap();
    let id = core.load_catalog(1);

    let updates = checked(&mut core, connect::Problem::Rejected);

    assert!(updates.contains(&Update::Trouble(NO_KEY_STORE.into())));
    let failed = Outcome::Failed(NO_KEY_STORE.into());
    assert_eq!(reports(&updates), [report(id, Kind::Catalog, failed)]);
}

/// A password refused by the store is said once, not at every step of the volume.
#[test]
fn a_change_beside_the_password_says_no_more_of_the_store() {
    let (_dir, mut core) = started("{}", KeyStore::Closed);
    assert!(core.set_setting("navidrome.password", "\"pw\"").is_err());

    assert_eq!(core.set_setting("output.volume", "0.5"), Ok(()));
}

/// The window knows these sentences of the service by their words.
#[test]
fn the_window_knows_the_sentences_it_translates() {
    let window = include_str!("../../../../ui/qml/troubles.js");
    for said in [NO_KEY_STORE, NO_NAVIDROME_SET_UP, NO_NAVIDROME, REFUSED] {
        assert!(window.contains(&format!("\"{said}\"")), "{said}");
    }
}

const PASSWORD: &str = "navidrome.password";
const TOKEN: &str = "audiomuse.token";
const URL: &str = "navidrome.url";

/// A settings folder whose key store holds a password and a token, and the core that
/// starts over `text` there with the store closed, which opens right after.
fn opened_late(text: &str) -> (tempfile::TempDir, Core) {
    let (dir, mut before) = started("{}", KeyStore::Memory);
    before.set_setting(PASSWORD, "\"kept\"").unwrap();
    before.set_setting(TOKEN, "\"ticket\"").unwrap();
    std::fs::write(dir.path().join("settings.yaml"), text).unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Closed);
    core.key_store = KeyStore::Memory;
    (dir, core)
}

/// What a `klangd` started now reads: address, password, token.
fn next_start(dir: &tempfile::TempDir) -> [String; 3] {
    let core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let settings = core.settings.get();
    let (navidrome, audiomuse) = (settings.navidrome, settings.audiomuse);
    [navidrome.url, navidrome.password, audiomuse.token]
}

/// The fields are empty without a store; left so, they delete nothing in it.
#[test]
fn empty_secrets_delete_nothing_unread() {
    let (dir, mut core) = opened_late("{}");
    core.connect();

    core.set_setting(PASSWORD, "\"\"").unwrap();
    core.set_setting(TOKEN, "\"\"").unwrap();

    assert_eq!(next_start(&dir), ["", "kept", "ticket"]);
}

#[test]
fn a_password_typed_and_emptied_leaves_the_kept_one() {
    let (dir, mut core) = opened_late("{}");
    core.key_store = KeyStore::Closed;
    assert!(core.set_setting(PASSWORD, "\"x\"").is_err());
    core.set_setting(PASSWORD, "\"\"").unwrap();

    core.key_store = KeyStore::Memory;
    core.connect();
    core.set_setting("output.volume", "0.5").unwrap();

    assert_eq!(next_start(&dir), ["", "kept", "ticket"]);
}

#[test]
fn what_is_typed_with_the_store_open_is_stored() {
    let (dir, mut core) = opened_late("{}");
    core.set_setting(URL, "\"http://127.0.0.1:10\"").unwrap();
    core.set_setting(PASSWORD, "\"new\"").unwrap();
    core.set_setting(TOKEN, "\"tok\"").unwrap();

    assert_eq!(next_start(&dir), ["http://127.0.0.1:10", "new", "tok"]);
}

/// Typed while the store was closed: stored with the next change, each where it was typed.
#[test]
fn what_was_typed_is_stored_once_the_store_opens() {
    let (dir, mut core) = opened_late("navidrome: {url: \"http://127.0.0.1:9\"}\n");
    core.key_store = KeyStore::Closed;
    core.set_setting(URL, "\"http://127.0.0.1:10\"").unwrap();
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    assert!(core.set_setting(TOKEN, "\"tok\"").is_err());

    core.key_store = KeyStore::Memory;
    core.connect();
    core.set_setting("output.volume", "0.5").unwrap();

    assert_eq!(next_start(&dir), ["http://127.0.0.1:10", "new", "tok"]);
}

/// "Connect" reads neither: two servers' address and password are not mixed.
#[test]
fn connect_keeps_what_was_entered_beside_a_password_in_the_file() {
    const TEXT: &str = "navidrome: {url: \"http://127.0.0.1:9\", password: old}\n";
    let (dir, mut core) = opened_late(TEXT);
    assert!(core.set_setting(URL, "\"http://127.0.0.1:10\"").is_err());
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());

    core.connect();

    let navidrome = core.settings.get().navidrome;
    assert_eq!(navidrome.url, "http://127.0.0.1:10");
    assert_eq!(navidrome.password, "new");
    let file = std::fs::read_to_string(dir.path().join("settings.yaml")).unwrap();
    assert_eq!(file, TEXT);
}

/// A file not read at the start is written by nothing, also once it is repaired.
#[test]
fn nothing_entered_beside_an_unread_file_is_kept() {
    const REPAIRED: &str = "navidrome: {url: \"http://127.0.0.1:9\"}\n";
    let (dir, mut core) = opened_late("notify: maybe\n");
    let file = dir.path().join("settings.yaml");
    std::fs::write(&file, REPAIRED).unwrap();
    core.connect();

    assert!(core.set_setting(URL, "\"\"").is_err());
    assert!(core.set_setting(PASSWORD, "\"new\"").is_err());
    assert!(core.set_setting(TOKEN, "\"\"").is_err());

    assert_eq!(std::fs::read_to_string(&file).unwrap(), REPAIRED);
    assert_eq!(next_start(&dir), ["http://127.0.0.1:9", "kept", "ticket"]);
}
