//! The first start: no server set up, no key store.

use super::*;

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

/// A core over `text` as its settings file, and what a missing address answers.
fn started(text: &str, store: KeyStore) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.yaml"), text).unwrap();
    let core = Core::at(dir.path().join("settings.yaml"), store);
    (dir, core)
}

fn connection(updates: &[Update]) -> Value {
    let wanted = klang_wire::Property::Player(klang_wire::Live::Connection);
    let json = updates.iter().rev().find_map(|u| value_of(u, wanted));
    serde_json::from_str(json.expect("no connection told")).unwrap()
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
}

/// A password refused by the store is said once, not at every step of the volume.
#[test]
fn a_change_beside_the_password_says_no_more_of_the_store() {
    let (_dir, mut core) = started("{}", KeyStore::Closed);
    assert!(core.set_setting("navidrome.password", "\"pw\"").is_err());

    assert_eq!(core.set_setting("output.volume", "0.5"), Ok(()));
}

/// One start: the file, the key store, what Navidrome says; and what is then told.
struct Start {
    name: &'static str,
    file: Option<&'static str>,
    store: KeyStore,
    navidrome: Option<connect::Problem>,
    /// `connection.navidrome.problem` and `connection.file.kind`.
    told: [Option<&'static str>; 2],
    /// The window's `trouble` after the start, and after "Connect".
    trouble: [&'static str; 2],
    load: Option<&'static str>,
}

const UNREAD: &str = "Settings file not read: ";

// One start to a line.
#[rustfmt::skip]
fn starts() -> Vec<Start> {
    use KeyStore::{Closed, Memory as Open};
    use connect::Problem::{Missing, Rejected as Refused, Unreachable as Away};
    const SET_UP: &str = NO_NAVIDROME_SET_UP;
    const STORE: &str = NO_KEY_STORE;
    const READ: Option<&str> = Some("navidrome: {url: \"http://127.0.0.1:9\"}\n");
    const HELD: Option<&str> = Some("navidrome: {url: \"http://127.0.0.1:9\", password: pw}\n");
    const BARE: Option<&str> = Some("audiomuse: {token: t}\n");
    const TYPO: Option<&str> = Some("notify: maybe\n");
    let start = |name, file, store, navidrome, told, trouble, load| {
        Start { name, file, store, navidrome, told, trouble, load }
    };
    let (missing, away) = (Some("missing"), Some("unreachable"));
    let (refused, held) = (Some("rejected"), Some("held"));
    let unread = [Some("unread"), Some("unread")];
    vec![
        start("first", None, Open, Some(Missing), [missing, None], [SET_UP; 2], Some(SET_UP)),
        start("first, no store", None, Closed, Some(Missing), [missing, None], [STORE; 2], Some(SET_UP)),
        start("away", READ, Open, Some(Away), [away, None], [NO_NAVIDROME; 2], Some(NO_NAVIDROME)),
        start("refused", READ, Open, Some(Refused), [refused, None], [REFUSED; 2], Some(REFUSED)),
        start("ok", READ, Open, None, [None, None], [""; 2], None),
        start("no store, away", READ, Closed, Some(Away), [away, None], [NO_NAVIDROME; 2], Some(NO_NAVIDROME)),
        start("no store, refused", READ, Closed, Some(Refused), [refused, None], [STORE; 2], Some(STORE)),
        start("no store, ok", READ, Closed, None, [None, None], [STORE, ""], None),
        start("held, away", HELD, Closed, Some(Away), [away, held], [NO_NAVIDROME; 2], Some(NO_NAVIDROME)),
        start("held, refused", HELD, Closed, Some(Refused), [refused, held], [REFUSED; 2], Some(REFUSED)),
        start("held, ok", HELD, Closed, None, [None, held], [""; 2], None),
        start("held, no address", BARE, Closed, Some(Missing), [missing, held], [SET_UP; 2], Some(SET_UP)),
        start("unread", TYPO, Open, Some(Missing), unread, [UNREAD; 2], Some(UNREAD)),
        start("unread, no store", TYPO, Closed, Some(Missing), unread, [UNREAD; 2], Some(UNREAD)),
    ]
}

/// `got` is `want`; of a file not read only the beginning is fixed.
fn says(got: &str, want: &str) -> bool {
    got == want || (want == UNREAD && got.starts_with(UNREAD))
}

/// The window's `trouble` is the last one told.
fn hear(trouble: &mut String, updates: &[Update]) {
    for update in updates {
        if let Update::Trouble(why) = update {
            trouble.clone_from(why);
        }
    }
}

/// A load asked before the checks are in: what is wrong with what they then tell.
fn check(core: &mut Core, start: &Start, trouble: &mut String, step: usize) -> Vec<String> {
    core.load_catalog(1);
    let navidrome = start.navidrome.clone().map_or(Check::Ok, Check::Failed);
    let updates = core.checked(Checks {
        navidrome,
        audiomuse: Check::Off,
    });
    hear(trouble, &updates);

    let mut wrong = Vec::new();
    let told = connection(&updates);
    let got = [&told["navidrome"]["problem"], &told["file"]["kind"]];
    let path = core.settings_file.display().to_string();
    if start.told[1].is_some() && told["file"]["path"] != path {
        wrong.push(format!("path {}", told["file"]["path"]));
    }
    if got.map(Value::as_str) != start.told {
        wrong.push(format!("told {got:?}"));
    }
    if !says(trouble, start.trouble[step]) {
        wrong.push(format!("trouble {trouble:?}"));
    }
    let failed = reports(&updates).into_iter().find_map(|r| match r.outcome {
        Outcome::Failed(why) => Some(why),
        _ => None,
    });
    let as_wanted = match (&failed, start.load) {
        (Some(got), Some(want)) => says(got, want),
        (got, want) => got.is_none() && want.is_none(),
    };
    if !as_wanted {
        wrong.push(format!("load {failed:?}"));
    }
    wrong
}

/// The starts of the table: what the window is told after the checks, after "Connect", and
/// that a change of the volume takes no reason away.
#[test]
fn every_start_names_why_nothing_loads() {
    let mut wrong = Vec::new();
    for start in starts() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.yaml");
        if let Some(text) = start.file {
            std::fs::write(&file, text).unwrap();
        }
        let mut core = Core::at(file, start.store);
        let mut trouble = String::new();
        hear(&mut trouble, &core.poll());
        let mut found = check(&mut core, &start, &mut trouble, 0);

        // "Connect" clears the window's trouble before it asks.
        trouble.clear();
        core.connect();
        found.extend(
            check(&mut core, &start, &mut trouble, 1)
                .into_iter()
                .map(|w| format!("again {w}")),
        );

        let changed: Vec<_> = core.change("output.volume", "0.5").into_iter().collect();
        hear(&mut trouble, &changed);
        if !says(&trouble, start.trouble[1]) {
            found.push(format!("after a change trouble {trouble:?}"));
        }
        wrong.extend(found.into_iter().map(|w| format!("{}: {w}", start.name)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A save that failed is taken back by the next that works, also while the server's reason
/// stands; then the volume says nothing again.
#[test]
fn a_save_that_works_again_takes_the_failure_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let mut core = Core::at(file.clone(), KeyStore::Memory);
    core.checked(Checks {
        navidrome: Check::Failed(connect::Problem::Unreachable),
        audiomuse: Check::Off,
    });
    // A folder in the file's place cannot be written.
    std::fs::create_dir(&file).unwrap();
    let failed = core.change("output.volume", "0.5");
    assert!(
        matches!(&failed, Some(Update::Trouble(why)) if why != NO_NAVIDROME),
        "{failed:?}"
    );

    std::fs::remove_dir(&file).unwrap();
    let saved = core.change("output.volume", "0.6");
    assert_eq!(saved, Some(Update::Trouble(NO_NAVIDROME.into())));
    assert_eq!(core.change("output.volume", "0.7"), None);
}

/// The window knows these sentences of the service by their words.
#[test]
fn the_window_knows_the_sentences_it_translates() {
    let window = include_str!("../../../../ui/qml/troubles.js");
    assert!(window.contains("\"Settings file not read: \""));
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
