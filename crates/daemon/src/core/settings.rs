//! The settings of the app: shown to the settings page, changed one value at a time, saved.

use std::path::Path;

use klang_player::{KeyStore, Settings};
use klang_wire::{Json, Live, PASSWORD, TOKEN, Update};
use serde_json::{Value, json};

use super::{Core, Origin, live};

/// The keys of the own look begin so.
const THEME: &str = "theme";

/// The correction of the headphones, set whole or value by value.
const CURVE: &str = "dsp.headphone-curve";
/// The values of the curve that make it the profile it is named after.
const CURVE_PROFILE: [&str; 2] = ["dsp.headphone-curve.bands", "dsp.headphone-curve.preamp-db"];

/// Which output device a change was made for.
#[derive(Clone, Copy)]
enum MadeFor<'a> {
    /// Whatever is there, as from the command line.
    Now,
    /// The one the window shows; none while it shows none.
    Device(Option<&'a str>),
}

/// What became of a change.
enum Done {
    Set,
    /// It was for another device.
    Dropped,
}

/// Whether `key` is of what each output device has its own.
fn is_sound(key: &str) -> bool {
    let curve = key.strip_prefix(CURVE);
    key == "dsp.preamp-db"
        || key.starts_with("dsp.eq.")
        || curve.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Said when no key store answers; `troubles.js` words it in German.
pub(super) const NO_KEY_STORE: &str = "The password needs a key store, such as KWallet or \
    GNOME Keyring; none answers. Unlock it, then press Connect in the settings.";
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
    format!("Settings file not read: {why}")
}

/// What stands before a server is asked; empty: nothing.
pub(super) fn standing(found: &Found) -> String {
    match &found.file {
        SettingsFile::Unread(why) => settings_unread(why),
        SettingsFile::Read if found.keyless => NO_KEY_STORE.to_string(),
        _ => String::new(),
    }
}

/// How the settings file stands since it was last read.
#[derive(Default, PartialEq)]
pub(super) enum SettingsFile {
    #[default]
    Read,
    /// It holds a secret and no key store takes it: its settings hold, nothing is written.
    Held,
    /// Not read, with why: the defaults stand, nothing is written.
    Unread(String),
}

/// What `read_settings` found.
#[derive(Default)]
pub(super) struct Found {
    pub(super) settings: Settings,
    pub(super) file: SettingsFile,
    /// No key store answered.
    pub(super) keyless: bool,
}

pub(super) fn read_settings(file: &Path, key_store: KeyStore) -> Found {
    match Settings::load_or_locked(file, key_store) {
        Ok((settings, locked)) => {
            let in_file =
                !settings.navidrome.password.is_empty() || !settings.audiomuse.token.is_empty();
            let keyless = locked.is_some();
            if let Some(why) = locked {
                log::warn!("{why}");
            }
            let file = match keyless && in_file {
                true => SettingsFile::Held,
                false => SettingsFile::Read,
            };
            Found {
                settings,
                file,
                keyless,
            }
        }
        Err(why) => Found {
            settings: Settings::default(),
            file: SettingsFile::Unread(why),
            keyless: false,
        },
    }
}

impl Core {
    /// Connects the haptics to the address in the settings; the answer is the `haptik` part
    /// of `connection`, kept so that a connection told again has it.
    pub(crate) fn connect_haptik(&mut self) -> Update {
        let problem = self
            .player
            .as_ref()
            .and_then(|player| player.connect_haptik(&self.settings.get().haptik.url).err());
        let said = match problem {
            Some(why) => json!({"state": "failed", "problem": "bad-address", "detail": why}),
            None => json!({"state": "asked"}),
        };
        self.servers["haptik"] = said.clone();

        Update::Haptik(Json::new(said.to_string()))
    }

    /// `servers` (each one's answer) with how the settings file and the key store stand.
    pub(super) fn connection(&self, mut servers: Value) -> Update {
        servers["keyless"] = json!(self.keyless);
        let path = self.settings_file.display().to_string();
        match &self.file {
            SettingsFile::Read => {}
            SettingsFile::Held => servers["file"] = json!({"kind": "held", "path": path}),
            SettingsFile::Unread(why) => {
                servers["file"] = json!({"kind": "unread", "path": path, "why": why});
                // The defaults have no address; that is not a first start.
                if servers["navidrome"]["problem"] == "missing" {
                    servers["navidrome"]["problem"] = json!("unread");
                }
            }
        }
        live(Live::Connection, servers.to_string())
    }

    /// The settings for the settings page, secrets included: they never go to the file,
    /// so they are not in the settings' own JSON.
    pub(crate) fn settings_json(&self) -> String {
        let settings = self.settings.get();
        let mut tree = serde_json::to_value(&settings).unwrap_or(Value::Null);
        tree["navidrome"]["password"] = json!(settings.navidrome.password);
        tree["audiomuse"]["token"] = json!(settings.audiomuse.token);
        if let Some(id) = settings.sound_of() {
            // Unsure: the last one known, while what is open is not.
            tree["sound-of"] = json!({"id": id, "unsure": settings.eq_device.is_none()});
        }
        tree["read"] = json!(self.reads);
        #[cfg(feature = "demo")]
        crate::demo_speaker::show(&mut tree, crate::demo_speaker::name().as_deref());
        tree.to_string()
    }

    /// Sets one value; what the window is then told of trouble.
    pub(crate) fn change(&mut self, key: &str, value: &str) -> Option<Update> {
        let done = self.set_setting(key, value);
        self.told(done)
    }

    /// Changes to the sound of the output `device` (none: of no device in particular),
    /// taken whole, or not at all where another device is there by now.
    pub(crate) fn change_sound(
        &mut self,
        device: Option<&str>,
        changes: &[(String, String)],
    ) -> Option<Update> {
        let changes: Vec<(&str, &str)> = changes
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        if !changes.iter().all(|(key, _)| is_sound(key)) {
            log::warn!("a change to a device's sound names another setting");
            return None;
        }
        match self.set_all(&changes, MadeFor::Device(device)) {
            Ok(Done::Dropped) => None,
            done => self.told(done.map(drop)),
        }
    }

    fn told(&mut self, done: Result<(), String>) -> Option<Update> {
        match done {
            Err(why) => {
                self.unsaved.clone_from(&why);
                Some(Update::Trouble(why))
            }
            Ok(()) if self.reading => None,
            Ok(()) => self.heard_saved(),
        }
    }

    /// Sets one value by its path ("output.volume"); `value` is JSON ("0.5", "\"smart\"").
    /// The player applies what changed at once; servers on the next start.
    /// Without a player the value is set in the cell alone.
    pub(crate) fn set_setting(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.set_all(&[(key, value)], MadeFor::Now).map(drop)
    }

    /// [`Core::set_setting`] for `changes` (key, value) that belong together.
    fn set_all(&mut self, changes: &[(&str, &str)], made: MadeFor) -> Result<Done, String> {
        // In one step: the player switches the sound of a device in the same value.
        let set = self
            .settings
            .change(|held| self.changed(held, changes, made))?;
        let Some(taken_along) = set else {
            return Ok(Done::Dropped);
        };
        let secret = changes
            .iter()
            .any(|(key, _)| [PASSWORD, TOKEN].contains(key));
        if let Some(player) = &self.player {
            player.take_settings();
        }
        self.heed_consent();
        if self.origin == Origin::Servers {
            for (key, value) in changes {
                self.edits.note(key, value);
            }
            for (key, secret) in &taken_along {
                self.edits.note(key, &json!(secret).to_string());
            }
        }
        if self.reading {
            // Saved with what is read, see `read_anew`.
            return Ok(Done::Set);
        }
        if self.file != SettingsFile::Read {
            return Err(self.standing.clone());
        }
        let quiet = self.keyless && !secret && taken_along.is_empty();
        match self.origin {
            Origin::Servers => match self.save() {
                // The file is written before the store is asked: said once, at the secret.
                Err(why) if why == NO_KEY_STORE && quiet => Ok(Done::Set),
                saved => saved.map(|()| Done::Set),
            },
            #[cfg(feature = "demo")]
            Origin::Demo => Ok(Done::Set),
        }
    }

    /// Makes `changes` in `held`: the secrets then to store for another account; none
    /// where nothing is set, the changes being for a device no longer there.
    fn changed(
        &self,
        held: &mut Settings,
        changes: &[(&str, &str)],
        made: MadeFor,
    ) -> Result<Option<Vec<(&'static str, String)>>, String> {
        if matches!(made, MadeFor::Device(device) if device != held.sound_of()) {
            return Ok(None);
        }

        let mut settings = held.clone();
        for (key, value) in changes {
            settings = apply(&settings, key, value)?;
        }
        let mut settings = self.silenced(settings);
        if !settings.eq_per_device {
            settings.eq_device = None;
            settings.eq_left = None;
        }
        let taken_along = mark_others(&mut settings, held);
        *held = settings;
        Ok(Some(taken_along))
    }

    /// The player changed a device's sound: saved, and the window told.
    pub(super) fn keep_sound(&mut self) -> Vec<Update> {
        let mut told = vec![live(Live::Settings, self.settings_json())];
        // While the file is read, what is read stands.
        let writes = !self.reading && self.file == SettingsFile::Read;
        if !writes || self.origin != Origin::Servers {
            return told;
        }
        match self.save() {
            // Said at the secret, not over a change of device.
            Err(why) if why != NO_KEY_STORE => {
                self.unsaved.clone_from(&why);
                told.push(Update::Trouble(why));
            }
            _ => {}
        }
        told
    }

    /// Writes the settings and keeps the secrets that changed.
    pub(super) fn save(&mut self) -> Result<(), String> {
        let saved = self.settings.save(&self.settings_file, self.key_store);
        match &saved {
            Ok(()) => self.edits.saved(),
            Err(why) if why.starts_with(KEY_STORE_SAYS) => self.edits.written(),
            Err(_) => {}
        }
        saved.map_err(worded)
    }

    /// After the settings are set: a load that ends now sees the no, see `Atlas::keep`.
    pub(super) fn heed_consent(&mut self) {
        if !self.settings.get().radio_browser {
            self.book.withdraw();
            self.atlas.forget();
        }
        self.heed_headphones();
    }
}

/// Where `settings` name another account than `before`, the stored secret is marked as the
/// earlier one's; a save that stores a secret takes the mark off. Whether the key store
/// answers shows only then. Returned: the secrets to store for the new account, by key.
fn mark_others(settings: &mut Settings, before: &Settings) -> Vec<(&'static str, String)> {
    let mut taken_along = Vec::new();
    let (server, was) = (&mut settings.navidrome, before.navidrome.account());
    let now = server.account();
    if now != was {
        mark(&mut server.password_of, was, &now, &server.password);
        taken_along.push((PASSWORD, server.password.clone()));
    }
    let (server, was) = (&mut settings.audiomuse, before.audiomuse.account());
    let now = server.account();
    if now != was {
        mark(&mut server.token_of, was, &now, &server.token);
        taken_along.push((TOKEN, server.token.clone()));
    }
    taken_along.retain(|(_, secret)| !secret.is_empty());
    taken_along
}

/// The first account stays marked: only a stored secret changes whose it is. Back at it
/// (`now`) with its secret known no mark is needed. An empty field may hide a stored one:
/// there the mark keeps a save from removing it.
fn mark(of: &mut String, was: String, now: &str, secret: &str) {
    if of.is_empty() {
        *of = was;
    } else if of == now && !secret.is_empty() {
        of.clear();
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
    if CURVE_PROFILE.contains(&key) {
        drop_name(settings, &mut changed);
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

/// Changed bands or preamp of the curve are no longer the profile named.
fn drop_name(was: &Settings, is: &mut Settings) {
    let (was, is) = (&was.dsp.headphone_curve, &mut is.dsp.headphone_curve);
    if was.filters.bands != is.filters.bands || was.preamp_db != is.preamp_db {
        is.name.clear();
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
            serde_json::json!({"style": "kante", "brightness": "light", "accent": "yellow", "tone": "warm", "from": "cover", "scheme": ""})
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
        let band = r#"[{"kind":"comb","hz":100.0,"gain-db":0.0,"q":1.0}]"#;
        let cases = [
            ("loudness", r#""a-later-one""#),
            ("loudness", "5"),
            ("dj", r#""every""#),
            ("dj-mode", r#""flow""#),
            ("mix.style.bars", r#""eight""#),
            ("mix.style.bars", r#"{"fixed":8}"#),
            ("haptics.prefs.follow", r#""band""#),
            ("dsp.eq.bands", band),
            ("dsp.magic.variant", r#""cathedral""#),
        ];
        let taken: Vec<_> = cases
            .iter()
            .filter(|(key, value)| apply(&Settings::default(), key, value).is_ok())
            .collect();
        assert!(taken.is_empty(), "{taken:?}");

        for (key, value) in [
            ("mix.style.bars", "8"),
            ("dsp.eq.bands", &band.replace("comb", "notch")),
            ("output.volume", "1"),
            ("dsp.magic.variant", r#""old-record""#),
            ("dsp.magic.variant", "null"),
            ("dsp.magic.old-record", "0.3"),
        ] {
            apply(&Settings::default(), key, value).unwrap();
        }
    }
}
