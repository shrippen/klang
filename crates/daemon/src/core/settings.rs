//! The settings of the app: shown to the settings page, changed one value at a time, saved.

use klang_player::Settings;
use klang_wire::{PASSWORD, TOKEN};
use serde_json::{Value, json};

use super::{Core, Origin};

/// Said when the settings file could not be read, with the reason.
pub(super) fn settings_unread(why: &str) -> String {
    format!("Settings file not read: {why}")
}

impl Core {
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
        match &self.player {
            Some(player) => player.set(settings),
            None => self.settings.set(settings),
        }
        if let Some(why) = &self.unreadable {
            return Err(format!("Settings not saved, file not read: {why}"));
        }
        match self.origin {
            Origin::Servers => self.settings.save(&self.settings_file, self.key_store),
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
            *slot = value;
            let made: Settings = serde_json::from_value(tree).map_err(|e| format!("{key}: {e}"))?;
            changed = made.with_secrets_of(settings);
        }
    }
    changed.output.heard = heard(settings, &changed);
    Ok(changed)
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
}
