//! The settings of the app: shown to the settings page, changed one value at a time, saved.

use std::path::Path;

use klang_player::{KeyStore, Settings};
use klang_wire::{Live, PASSWORD, TOKEN, Update};
use serde_json::{Value, json};

use super::{Core, Origin, live};

/// The keys of the own look begin so.
const THEME: &str = "theme";

/// Said when no key store answers; `troubles.js` words it in German.
pub(super) const NO_KEY_STORE: &str =
    "The password needs a key store, such as KWallet or GNOME Keyring; none answers.";
/// How the player begins a key store's reasons (`secrets.rs`).
const KEY_STORE_SAYS: &str = "key store: ";

/// `why` in the person's words if the key store said it; the log keeps its own.
fn worded(why: String) -> String {
    if !why.starts_with(KEY_STORE_SAYS) {
        return why;
    }
    log::warn!("{why}");
    NO_KEY_STORE.to_string()
}

/// Said when the settings file could not be read, with the reason.
pub(super) fn settings_unread(why: &str) -> String {
    if why.starts_with(KEY_STORE_SAYS) {
        return worded(why.to_string());
    }
    format!("Settings file not read: {why}")
}

/// What `read_settings` found.
#[derive(Default)]
pub(super) struct Found {
    pub(super) settings: Settings,
    /// Why the file is not to be written: it could not be read (then the defaults stand),
    /// or it holds a password no key store took (then it stands).
    pub(super) unreadable: Option<String>,
    /// No key store answered.
    pub(super) keyless: bool,
}

pub(super) fn read_settings(file: &Path, key_store: KeyStore) -> Found {
    match Settings::load_or_locked(file, key_store) {
        Ok((settings, locked)) => {
            let in_file =
                !settings.navidrome.password.is_empty() || !settings.audiomuse.token.is_empty();
            let keyless = locked.is_some();
            let unsaved = locked
                .inspect(|why| log::warn!("{why}"))
                .filter(|_| in_file);
            Found {
                settings,
                unreadable: unsaved,
                keyless,
            }
        }
        Err(why) => Found {
            settings: Settings::default(),
            unreadable: Some(why),
            keyless: false,
        },
    }
}

impl Core {
    /// `servers` (each one's answer) with how the settings file and the key store stand.
    pub(super) fn connection(&self, mut servers: Value) -> Update {
        servers["keyless"] = json!(self.keyless);
        if let Some(why) = &self.unreadable {
            servers["file"] = json!({"path": self.settings_file.display().to_string(), "why": why});
            // The defaults have no address; that is not a first start.
            if servers["navidrome"]["problem"] == "missing" {
                servers["navidrome"]["problem"] = json!("unread");
            }
        }
        live(Live::Connection, servers.to_string())
    }

    /// A file not taken over, or a key store that did not answer, is tried again.
    pub(super) fn reread(&mut self) {
        let waits = self.unreadable.is_some() || self.keyless;
        if self.origin != Origin::Servers || !waits {
            return;
        }
        let mut found = read_settings(&self.settings_file, self.key_store);
        // Still broken: what is in memory stays.
        if found.unreadable.is_some() && !found.keyless {
            self.unreadable = found.unreadable;
            return;
        }
        // Still no store: nothing new, and what was entered since stays.
        if found.keyless && self.keyless {
            return;
        }
        // A password typed is newer than what the file or a store holds.
        if self.typed {
            found.settings.navidrome.password = self.settings.get().navidrome.password;
        }
        self.settings.set(self.silenced(found.settings));
        self.unreadable = found.unreadable;
        self.keyless = found.keyless;
        if self.typed
            && !self.keyless
            && let Err(why) = self.settings.save(&self.settings_file, self.key_store)
        {
            log::warn!("{why}");
        }
        // What was said of the file is over.
        self.pending.push(Update::Trouble(String::new()));
    }

    /// The settings for the settings page, secrets included: they never go to the file,
    /// so they are not in the settings' own JSON.
    pub(crate) fn settings_json(&self) -> String {
        let settings = self.settings.get();
        let mut tree = serde_json::to_value(&settings).unwrap_or(Value::Null);
        tree["navidrome"]["password"] = json!(settings.navidrome.password);
        tree["audiomuse"]["token"] = json!(settings.audiomuse.token);
        tree.to_string()
    }

    /// Sets one value by its path ("output.volume"); `value` is JSON ("0.5", "\"smart\"").
    /// The player applies what changed at once; servers on the next start.
    /// Without a player the value is set in the cell alone.
    pub(crate) fn set_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        let settings = self.silenced(apply(&self.settings.get(), key, value)?);
        let consent = settings.radio_browser;
        // A password typed is a password to be judged.
        let secret = key == PASSWORD || key == TOKEN;
        if key == PASSWORD && !settings.navidrome.password.is_empty() {
            self.typed = true;
        }
        match &self.player {
            Some(player) => player.set(settings),
            None => self.settings.set(settings),
        }
        // After the setting is set: a load that ends now sees the no, see `Atlas::keep`.
        if !consent {
            self.book.withdraw();
            self.atlas.forget();
        }
        if let Some(why) = &self.unreadable {
            return Err(format!("Settings not saved, file not read: {why}"));
        }
        match self.origin {
            Origin::Servers => match self.settings.save(&self.settings_file, self.key_store) {
                // The file is written before the store is asked: said once, at the secret.
                Err(why) if why.starts_with(KEY_STORE_SAYS) && self.keyless && !secret => Ok(()),
                saved => saved.map_err(worded),
            },
            #[cfg(feature = "demo")]
            Origin::Demo => Ok(()),
        }
    }
}

/// `settings` with the value at `key` ("output.volume") set to `value` (JSON). The secrets
/// are not in the settings' JSON (they never go to the file): they are set by name, and
/// every other change keeps them.
pub(super) fn apply(settings: &Settings, key: &str, value: &str) -> Result<Settings, String> {
    let value: Value = serde_json::from_str(value).map_err(|e| format!("{key}: {e}"))?;
    let mut changed = settings.clone();
    let text = || {
        value
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{key}: not text"))
    };
    match key {
        PASSWORD => changed.navidrome.password = text()?,
        TOKEN => changed.audiomuse.token = text()?,
        _ => {
            let mut tree = serde_json::to_value(settings).map_err(|e| e.to_string())?;
            let pointer = format!("/{}", key.replace('.', "/"));
            let slot = tree
                .pointer_mut(&pointer)
                .ok_or_else(|| format!("no setting {key}"))?;
            *slot = value.clone();
            let made: Settings = serde_json::from_value(tree).map_err(|e| format!("{key}: {e}"))?;
            // The file's reader takes an unknown word as the default; whoever sets one is told.
            // `theme` alone takes any: its words are the window's.
            if !key.starts_with(THEME) && !holds(&made, &pointer, &value)? {
                return Err(format!("{key}: unknown value"));
            }
            changed = made.with_secrets_of(settings);
        }
    }
    changed.output.heard = heard(settings, &changed);
    Ok(changed)
}

/// Whether `settings` say at `pointer` what was asked there.
fn holds(settings: &Settings, pointer: &str, asked: &Value) -> Result<bool, String> {
    let made = serde_json::to_value(settings).map_err(|e| e.to_string())?;
    let made = made.pointer(pointer).unwrap_or(&Value::Null);
    Ok(same_words(asked, made))
}

/// Whether every word `asked` for is in `made`, and no word stands there for something
/// else. Numbers may differ, as a float does from what was typed.
fn same_words(asked: &Value, made: &Value) -> bool {
    match (asked, made) {
        (Value::String(_), _) | (_, Value::String(_)) => asked == made,
        (Value::Object(asked), _) => asked
            .iter()
            .all(|(key, value)| same_words(value, made.get(key).unwrap_or(&Value::Null))),
        (Value::Array(asked), Value::Array(made)) => {
            asked.len() == made.len() && asked.iter().zip(made).all(|(a, m)| same_words(a, m))
        }
        _ => true,
    }
}

/// The last volume above silence, for unmuting.
fn heard(was: &Settings, is: &Settings) -> f32 {
    [is.output.volume, was.output.volume]
        .into_iter()
        .find(|volume| *volume > 0.0)
        .unwrap_or(was.output.heard)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings page sets the own look value by value.
    #[test]
    fn a_part_of_the_own_theme_is_set_alone() {
        let light = apply(&Settings::default(), "theme.brightness", "\"light\"").unwrap();
        let cover = apply(&light, "theme.from", "\"cover\"").unwrap();

        let tree = serde_json::to_value(&cover).unwrap();
        assert_eq!(
            tree["theme"],
            serde_json::json!({"brightness": "light", "accent": "yellow", "tone": "warm", "from": "cover"})
        );
        let odd = apply(&cover, "theme.from", "\"moon\"").unwrap();
        assert_eq!(odd.theme.from, klang_player::AccentFrom::Chosen);
    }

    #[test]
    fn silence_keeps_the_volume_of_before() {
        let loud = apply(&Settings::default(), "output.volume", "0.5").unwrap();
        let silent = apply(&loud, "output.volume", "0").unwrap();
        assert_eq!((silent.output.volume, silent.output.heard), (0.0, 0.5));
        // Still silent, another setting changed.
        let still = apply(&silent, "notify", "false").unwrap();
        assert_eq!(still.output.heard, 0.5);

        // A file from before `heard` was kept.
        let mut old = Settings::default();
        old.output.volume = 0.3;
        let silent = apply(&old, "output.volume", "0").unwrap();
        assert_eq!(silent.output.heard, 0.3);

        // One that was silent already: nobody knows what was heard.
        let mut old = Settings::default();
        old.output.volume = 0.0;
        let still = apply(&old, "output.volume", "0").unwrap();
        assert_eq!(still.output.heard, 0.0);
    }

    /// Leniency is for the file alone: whoever sets a value hears that klang has none such.
    #[test]
    fn an_unknown_value_is_not_set() {
        let band = r#"[{"kind":"comb","hz":100.0,"gain_db":0.0,"q":1.0}]"#;
        let cases = [
            ("loudness", r#""a-later-one""#),
            ("loudness", "5"),
            ("dj", r#""every""#),
            ("dj-mode", r#""flow""#),
            ("mix.style.bars", r#""eight""#),
            ("mix.style.bars", "8"),
            ("haptik.prefs.follow", r#""band""#),
            ("dsp.eq.bands", band),
        ];
        let taken: Vec<_> = cases
            .iter()
            .filter(|(key, value)| apply(&Settings::default(), key, value).is_ok())
            .collect();
        assert!(taken.is_empty(), "{taken:?}");

        for (key, value) in [
            ("mix.style.bars", r#"{"fixed":8}"#),
            ("dsp.eq.bands", &band.replace("comb", "notch")),
            ("output.volume", "1"),
        ] {
            apply(&Settings::default(), key, value).unwrap();
        }
    }
}
