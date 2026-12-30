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

use klang_player::Settings;
use klang_wire::{Live, PASSWORD, TOKEN, Update};

use super::settings::{Found, SettingsFile, apply, read_settings, standing};
use super::{Core, NO_KEY_STORE, Origin, live};

/// The keys of a server's address, user and secret.
const NAVIDROME: [&str; 3] = ["navidrome.url", "navidrome.user", PASSWORD];
/// AudioMuse-AI has no user.
const AUDIOMUSE: [&str; 3] = ["audiomuse.url", "", TOKEN];

/// Address, user and secret of one server.
type SignIn = [String; 3];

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

        let navidrome = |of: &Settings| {
            let server = &of.navidrome;
            [&server.url, &server.user, &server.password].map(String::clone)
        };
        let signs_in = [navidrome(held), navidrome(&settings)];
        let [url, user, password] = self.sign_in(NAVIDROME, signs_in, found.keyless);
        settings.navidrome.url = url;
        settings.navidrome.user = user;
        settings.navidrome.password = password;

        let audiomuse = |of: &Settings| {
            [
                of.audiomuse.url.clone(),
                String::new(),
                of.audiomuse.token.clone(),
            ]
        };
        let signs_in = [audiomuse(held), audiomuse(&settings)];
        let [url, _, token] = self.sign_in(AUDIOMUSE, signs_in, found.keyless);
        settings.audiomuse.url = url;
        settings.audiomuse.token = token;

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

    /// How klang signs in at the server of `keys`: as edited (`held`), else as `fresh`.
    ///
    /// ```text
    ///   nothing edited, or no address beside it   fresh
    ///   the same address                          each field edited, else fresh
    ///   another address                           held; what is empty there, fresh
    /// ```
    fn sign_in(
        &mut self,
        keys: [&str; 3],
        [held, mut fresh]: [SignIn; 2],
        keyless: bool,
    ) -> SignIn {
        let same_address = held[0] == fresh[0];
        // No store answers now: the secret known for this very sign-in still holds.
        if keyless && same_address && held[1] == fresh[1] && fresh[2].is_empty() {
            fresh[2].clone_from(&held[2]);
        }

        let edited = keys.map(|key| self.has(key));
        if !edited.contains(&true) || (held[0].is_empty() && !same_address) {
            self.forget(&keys);
            return fresh;
        }

        let mut fields = held.into_iter().zip(fresh).zip(edited);
        std::array::from_fn(|_| {
            let ((held, fresh), edited) = fields.next().unwrap_or_default();
            match edited || (!same_address && !held.is_empty()) {
                true => held,
                false => fresh,
            }
        })
    }
}

fn is_secret(key: &str) -> bool {
    key == PASSWORD || key == TOKEN
}

impl Core {
    /// "Connect": reads file and key store anew, then asks the servers.
    pub(crate) fn reconnect(&mut self) {
        if self.origin == Origin::Servers {
            self.reread();
        }
        self.connect();
    }

    fn reread(&mut self) {
        // The settings are set below without a player.
        self.player = None;
        self.unsaved.clear();
        let found = read_settings(&self.settings_file, self.key_store);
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
