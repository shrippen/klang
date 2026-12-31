//! What the status shows of the core.

use klang_navidrome::Song;

use super::{Core, Pick, Want};
use crate::mixer::Made;

impl Core {
    /// The song playing: the lead once it is on, or the loudest voice.
    /// `followed` is the source whose position and length the engine reports: a part
    /// played once, it is the song shown, so title and progress belong together.
    pub(crate) fn playing(&self, followed: Option<&str>) -> Option<Song> {
        if let Some(lead) = self.lead.as_ref().filter(|lead| lead.onset.on()) {
            return Some(lead.song.clone());
        }
        let part = |id: &&str| self.parts.iter().any(|part| part == id);
        if let Some(song) = followed.filter(part).and_then(|id| self.song(id)) {
            return Some(song);
        }
        self.loudest.as_ref().and_then(|id| match &self.want {
            Want::Scene { parts, .. } => parts
                .iter()
                .filter_map(|part| part.piece.song())
                .find(|song| &song.id == id)
                .cloned(),
            _ => None,
        })
    }

    pub(crate) fn in_scene(&self) -> bool {
        matches!(&self.want, Want::Scene { parts, .. } if !parts.is_empty())
    }

    /// The voices the engine reports, each named by its song.
    pub(crate) fn voices(&self, engine: Vec<(String, f32, f32)>) -> Vec<(String, f32, f32)> {
        engine
            .into_iter()
            .filter_map(|(id, level, heard)| match self.names.get(&id) {
                Some(piece) => Some((piece.song()?.id.clone(), level, heard)),
                None => Some((id, level, heard)),
            })
            .collect()
    }

    /// What follows, once picked.
    pub(crate) fn next(&self) -> Option<(Song, Made)> {
        match &self.pick {
            Pick::Ready(next) => Some((next.song.clone(), next.made.clone())),
            _ => None,
        }
    }
}
