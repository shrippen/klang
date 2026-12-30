//! Fetching the Milkdrop presets, as the window asks for it, and how that stands:
//! {state: loading|done|stopped|failed, got, of, folder, why, run}. `why` of "done" is "there"
//! where nothing had to be loaded; `run` tells one fetch's word from the next one's.

use std::path::PathBuf;

use klang_player::{
    PRESET_BYTES, PRESET_NAME, Pack, PresetFailure, PresetFetch, PresetState, PresetsCame,
    PresetsHow, preset_folder, preset_home, preset_packs,
};
use klang_wire::{Collection, Live, Update};
use serde_json::{Value, json};

use super::{Core, Origin, live};

/// Where the collection comes from and goes to, and the fetch under way.
pub(super) struct Presets {
    pub(super) from: Vec<Pack>,
    pub(super) home: PathBuf,
    fetch: Option<PresetFetch>,
    told: Value,
    /// Fetches asked for.
    run: u64,
}

impl Default for Presets {
    fn default() -> Presets {
        Presets {
            from: preset_packs(),
            home: preset_home(),
            fetch: None,
            told: Value::Null,
            run: 0,
        }
    }
}

impl Core {
    pub(crate) fn collection(&mut self, wish: Collection) {
        match wish {
            // one at a time
            Collection::Fetch if self.presets.fetch.is_none() => {
                let home = self.preset_home();
                let presets = &mut self.presets;
                let from = presets.from.clone();
                presets.fetch = Some(PresetFetch::start(from, home));
                presets.run += 1;
            }
            Collection::Fetch => {}
            Collection::Stop => {
                if let Some(fetch) = &self.presets.fetch {
                    fetch.stop();
                }
            }
        }
    }

    /// Where a fetch goes: the demo's into its own cache, never into the person's data.
    fn preset_home(&self) -> PathBuf {
        match self.origin {
            Origin::Servers => self.presets.home.clone(),
            #[cfg(feature = "demo")]
            Origin::Demo => self.cache_dir().join("milkdrop"),
        }
    }

    /// What has changed of the fetch.
    pub(super) fn presets_news(&mut self) -> Option<Update> {
        let home = self.preset_home();
        let presets = &mut self.presets;
        let fetch = presets.fetch.as_ref()?;
        let state = fetch.state();
        let mut collection = home.join(PRESET_NAME);
        let (word, why) = match &state {
            PresetState::Running => ("loading", ""),
            PresetState::Ended(Ok(PresetsCame { folder, how })) => {
                collection.clone_from(folder);
                match how {
                    PresetsHow::Fetched => ("done", ""),
                    PresetsHow::There => ("done", "there"),
                }
            }
            PresetState::Ended(Err(PresetFailure::Stopped)) => ("stopped", ""),
            PresetState::Ended(Err(why)) => ("failed", reason(*why)),
        };
        let told = json!({
            "state": word,
            "got": fetch.got(),
            "of": PRESET_BYTES,
            "folder": preset_folder(&collection),
            "why": why,
            "run": presets.run,
        });
        if matches!(state, PresetState::Ended(_)) {
            presets.fetch = None;
        }
        if told == presets.told {
            return None;
        }
        presets.told = told;
        Some(live(Live::Presets, presets.told.to_string()))
    }
}

fn reason(why: PresetFailure) -> &'static str {
    match why {
        PresetFailure::Unreachable => "unreachable",
        PresetFailure::Refused => "refused",
        PresetFailure::Full => "full",
        PresetFailure::Archive => "archive",
        PresetFailure::Write | PresetFailure::Stopped => "write",
    }
}

#[cfg(test)]
mod tests;
