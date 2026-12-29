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
    const SAID: &str =
        "The password needs a key store, such as KWallet or GNOME Keyring; none answers.";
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
