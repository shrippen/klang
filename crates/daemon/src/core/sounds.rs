//! Answers from the loaded catalog, at once and without the server: the nearest song to a
//! mood, by tempo, the stepping stones between two songs, a plan filling a span of time.

use klang_player::catalog;
use serde_json::{Value, json};

use super::Core;

impl Core {
    pub(crate) fn nearest(&self, valence: f32, energy: f32, skip: &[String]) -> String {
        catalog::nearest(&self.sounds, valence, energy, skip)
            .map(|sound| sound.song.id.clone())
            .unwrap_or_default()
    }

    pub(crate) fn nearest_many(
        &self,
        valence: f32,
        energy: f32,
        bpm: f32,
        count: usize,
        skip: &[String],
    ) -> String {
        let tempo = match bpm > 0.0 {
            true => catalog::Tempo::Near(bpm),
            false => catalog::Tempo::Ignored,
        };
        let found: Vec<Value> =
            catalog::nearest_many(&self.sounds, valence, energy, tempo, count, skip)
                .into_iter()
                .map(|(sound, dist)| json!({"id": sound.song.id, "dist": dist}))
                .collect();
        json!(found).to_string()
    }

    pub(crate) fn by_tempo(&self, bpm: f32, skip: &[String]) -> String {
        catalog::by_tempo(&self.sounds, bpm, skip)
            .map(|sound| sound.song.id.clone())
            .unwrap_or_default()
    }

    pub(crate) fn bridge_path(&self, from: &str, to: &str, steps: usize) -> String {
        let find = |id: &str| self.sounds.iter().find(|sound| sound.song.id == id);
        let (Some(from), Some(to)) = (find(from), find(to)) else {
            return "[]".into();
        };
        let ids: Vec<String> = catalog::bridge(&self.sounds, from, to, steps)
            .into_iter()
            .map(|sound| sound.song.id)
            .collect();
        json!(ids).to_string()
    }

    /// Catalog songs laid along an energy arc to fill `seconds`, as a JSON array of
    /// `{id, at, len, cut}`.
    pub(crate) fn fill_plan(&self, seconds: f32, arc: &[f32]) -> String {
        let plan: Vec<Value> = catalog::fill(&self.sounds, seconds, arc)
            .into_iter()
            .map(|slot| json!({"id": slot.sound.song.id, "at": slot.at, "len": slot.len, "cut": slot.cut}))
            .collect();
        json!(plan).to_string()
    }
}
