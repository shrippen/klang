//! Fetching the Milkdrop presets, as the window asks for it, and how that stands:
//! {state: loading|stopping|done|stopped|failed, got, of, folder, why}.

use std::path::PathBuf;

use klang_player::{
    PRESET_BYTES, Pack, PresetFailure, PresetFetch, PresetState, preset_folder, preset_home,
    preset_packs,
};
use klang_wire::{Collection, Live, Update};
use serde_json::{Value, json};

use super::{Core, live};

/// Where the collection comes from and goes to, and the fetch under way.
pub(super) struct Presets {
    pub(super) from: Vec<Pack>,
    pub(super) home: PathBuf,
    fetch: Option<PresetFetch>,
    told: Value,
}

impl Default for Presets {
    fn default() -> Presets {
        Presets {
            from: preset_packs(),
            home: preset_home(),
            fetch: None,
            told: Value::Null,
        }
    }
}

impl Core {
    pub(crate) fn collection(&mut self, wish: Collection) {
        match wish {
            // one at a time
            Collection::Fetch if self.presets.fetch.is_none() => {
                let presets = &mut self.presets;
                let (from, home) = (presets.from.clone(), presets.home.clone());
                presets.fetch = Some(PresetFetch::start(from, home));
            }
            Collection::Fetch => {}
            Collection::Stop => {
                if let Some(fetch) = &self.presets.fetch {
                    fetch.stop();
                }
            }
        }
    }

    /// What has changed of the fetch.
    pub(super) fn presets_news(&mut self) -> Option<Update> {
        let presets = &mut self.presets;
        let fetch = presets.fetch.as_ref()?;
        let state = fetch.state();
        let (word, why) = match state {
            PresetState::Running => ("loading", ""),
            PresetState::Stopping => ("stopping", ""),
            PresetState::Ended(Ok(())) => ("done", ""),
            PresetState::Ended(Err(PresetFailure::Stopped)) => ("stopped", ""),
            PresetState::Ended(Err(why)) => ("failed", reason(why)),
        };
        let told = json!({
            "state": word,
            "got": fetch.got(),
            "of": PRESET_BYTES,
            "folder": preset_folder(&presets.home),
            "why": why,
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
