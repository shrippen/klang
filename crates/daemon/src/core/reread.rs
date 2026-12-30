//! "Connect" reads the settings file and the key store anew: a repaired file, an opened
//! store count without a new start.
//!
//! ```text
//!   file + key store ──▶ fresh ──┐
//!   Edits (set in the window,    ├──▶ the settings ──▶ window, and saved if anything was
//!          not saved yet) ───────┘                     edited
//! ```
//! What was edited wins. Address, user and secret of a server go together: a password typed
//! beside one address is never sent to another.

use klang_player::{KeyStore, Settings};
use klang_wire::{Live, PASSWORD, TOKEN, Update};

use super::settings::{Found, SettingsFile, apply, read_settings, standing};
use super::{Arrived, Core, NO_KEY_STORE, Origin, live};
use crate::views;

/// The keys of a server's address, user and secret.
const NAVIDROME: [&str; 3] = ["navidrome.url", "navidrome.user", PASSWORD];
/// AudioMuse-AI has no user.
const AUDIOMUSE: [&str; 3] = ["audiomuse.url", "", TOKEN];

/// How klang signs in at one server.
struct SignIn {
    url: String,
    user: String,
    secret: String,
    /// Whose the key store's secret is, if not this account's (`Navidrome::password_of`).
    secret_of: String,
    account: String,
}

impl SignIn {
    fn navidrome(of: &Settings) -> SignIn {
        let server = of.navidrome.clone();
        SignIn {
            account: server.account(),
            url: server.url,
            user: server.user,
            secret: server.password,
            secret_of: server.password_of,
        }
    }

    fn audiomuse(of: &Settings) -> SignIn {
        let server = of.audiomuse.clone();
        SignIn {
            account: server.account(),
            url: server.url,
            user: String::new(),
            secret: server.token,
            secret_of: server.token_of,
        }
    }
}

/// What was set in the window and is not saved: key and JSON value, in the order set.
#[derive(Default)]
pub(super) struct Edits(Vec<(String, String)>);

impl Edits {
    /// `value` is now set at `key`. An empty secret is none typed: its field was empty
    /// because no store answered.
    pub(super) fn note(&mut self, key: &str, value: &str) {
        let below = format!("{key}.");
        self.0
            .retain(|(old, _)| old != key && !old.starts_with(&below));
        let emptied = is_secret(key) && value == "\"\"";
        if !emptied {
            self.0.push((key.to_string(), value.to_string()));
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(edited, _)| edited == key)
    }

    fn forget(&mut self, keys: &[&str]) {
        self.0.retain(|(key, _)| !keys.contains(&key.as_str()));
    }

    /// All are in the file and the key store.
    pub(super) fn saved(&mut self) {
        self.0.clear();
    }

    /// The file is written, the key store refused.
    pub(super) fn written(&mut self) {
        self.0.retain(|(key, _)| is_secret(key));
    }

    /// `fresh` with the edits, `held` being the settings they were made in.
    fn laid_over(&mut self, held: &Settings, found: &Found) -> Settings {
        let mut settings = found.settings.clone();

        let (window, fresh) = (SignIn::navidrome(held), SignIn::navidrome(&settings));
        let navidrome = self.sign_in(NAVIDROME, window, fresh, found.keyless);
        settings.navidrome.url = navidrome.url;
        settings.navidrome.user = navidrome.user;
        settings.navidrome.password = navidrome.secret;
        settings.navidrome.password_of = navidrome.secret_of;

        let (window, fresh) = (SignIn::audiomuse(held), SignIn::audiomuse(&settings));
        let audiomuse = self.sign_in(AUDIOMUSE, window, fresh, found.keyless);
        settings.audiomuse.url = audiomuse.url;
        settings.audiomuse.token = audiomuse.secret;
        settings.audiomuse.token_of = audiomuse.secret_of;

        let others = self.0.iter();
        let others =
            others.filter(|(key, _)| ![NAVIDROME, AUDIOMUSE].concat().contains(&key.as_str()));
        for (key, value) in others {
            match apply(&settings, key, value) {
                Ok(edited) => settings = edited,
                Err(why) => log::warn!("not set again: {why}"),
            }
        }
        settings
    }

    /// How klang signs in at the server of `keys`: as the `window` shows it or as `fresh`,
    /// never a mix of two accounts.
    ///
    /// ```text
    ///   nothing edited, or no address shown   fresh
    ///   the same account                      fresh, with the secret typed
    ///   another account                       the window's; an empty secret stays empty
    /// ```
    fn sign_in(
        &mut self,
        keys: [&str; 3],
        mut window: SignIn,
        mut fresh: SignIn,
        keyless: bool,
    ) -> SignIn {
        let [new_url, new_user, typed] = keys.map(|key| self.has(key));
        if window.account == fresh.account {
            // No store answers now: the secret known for this account still holds.
            let unknown = keyless && fresh.secret.is_empty();
            if typed || unknown {
                fresh.secret = window.secret;
            }
            return fresh;
        }

        let no_address = window.url.is_empty() && !new_url;
        if no_address || !(new_url || new_user || typed) {
            self.forget(&keys);
            return fresh;
        }

        // What is stored belongs to the file's account, unless the store is open and klang
        // stores the window's.
        if keyless || window.secret.is_empty() {
            window.secret_of = match fresh.secret_of.is_empty() {
                true => fresh.account,
                false => fresh.secret_of,
            };
        }
        window
    }
}

fn is_secret(key: &str) -> bool {
    key == PASSWORD || key == TOKEN
}

impl Core {
    /// "Connect": reads file and key store anew, then asks the servers.
    pub(crate) fn reconnect(&mut self) {
        if self.origin != Origin::Servers {
            self.connect();
            return;
        }
        // The key store may be asking the person; it asks once.
        if self.reading {
            return;
        }

        self.leave();
        self.tell_checking();
        self.reading = true;
        let (file, key_store) = (self.settings_file.clone(), self.key_store);
        // Memory is kept per thread.
        if key_store != KeyStore::System {
            self.read_anew(read_settings(&file, key_store));
            return;
        }
        let results = self.loads.0.clone();
        std::thread::spawn(move || {
            let found = read_settings(&file, key_store);
            let _ = results.send(Arrived::Read(Box::new(found)));
        });
    }

    /// File and key store are read: what was edited is laid over them, and the servers are
    /// asked.
    pub(super) fn read_anew(&mut self, found: Found) {
        self.reading = false;
        self.unsaved.clear();
        self.take_found(found);
        // How file and key store stand, in time for the check.
        let told = self.connection(views::checking());
        self.pending.push(told);
        self.ask_servers();
    }

    fn take_found(&mut self, found: Found) {
        self.standing = standing(&found);
        if matches!(found.file, SettingsFile::Unread(_)) {
            // The settings stay as they were, and what was edited waits for the repair.
            self.file = found.file;
            return;
        }

        let settings = self.edits.laid_over(&self.settings.get(), &found);
        let settings = self.silenced(settings);
        self.settings.set(settings);
        self.heed_consent();
        self.file = found.file;
        self.keyless = found.keyless;
        if self.file == SettingsFile::Read && !self.edits.is_empty() {
            self.unsaved = self.save().err().unwrap_or_default();
        }
        self.reads += 1;
        let told = live(Live::Settings, self.settings_json());
        self.pending.push(told);
    }

    /// What the window's banner says: a change not saved, else why nothing loads.
    pub(super) fn said(&self) -> String {
        match self.unsaved.is_empty() {
            true => self.standing.clone(),
            false => self.unsaved.clone(),
        }
    }

    /// A change was saved; what the window is then told. A secret the key store does not
    /// take stays said. A failure that is over gives way to what stands, maybe nothing; any
    /// other saved change takes no standing reason away.
    pub(super) fn heard_saved(&mut self) -> Option<Update> {
        let left = match self.edits.is_empty() {
            true => "",
            false => NO_KEY_STORE,
        };
        let before = std::mem::replace(&mut self.unsaved, left.to_string());
        let news = before != left || self.said().is_empty();
        news.then(|| Update::Trouble(self.said()))
    }
}
