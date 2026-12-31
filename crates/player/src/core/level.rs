//! Which ReplayGain value each song gets. `smart`: the album's while the song stands next to
//! its album neighbour in the queue, else its own.
//!
//! ```text
//!  queue:   x │ Abbey Road 1 │ Abbey Road 2 │ y │ Abbey Road 9
//!  smart:   track    album          album     track      track
//! ```
//!
//! Decided as a song's source is built. What waits to begin is decided again when the queue
//! changes; what has begun keeps its value until the setting changes.

use klang_engine::Source;
use klang_navidrome::Song;

use super::parts::gain_db;
use super::{Core, Lead, Pick, Piece};
use crate::mixer::album_goes_on;
use crate::settings::Loudness;

impl Core {
    /// The correction of a source now built: one that already sounds under `id` keeps its
    /// own.
    pub(super) fn level_of(&self, id: &str, piece: &Piece) -> f32 {
        let Some(song) = piece.song() else {
            return 0.0;
        };
        let sounding = self.scene.iter().find(|source| source.id == id);
        match sounding.filter(|source| !self.waits_as_pick(&source.id)) {
            Some(source) if source.track.id == song.id => source.track.gain_db,
            _ => self.level_anew(id, song),
        }
    }

    /// `lead` is about to take over. Is it the song playing, going on where that one is (an
    /// undo, a queue taken up again), its value stays.
    pub(super) fn keep_level(&self, lead: &mut Source) {
        let goes_on =
            |old: &&Lead| old.song.id == lead.track.id && self.rendered_s() == lead.start_s;
        let Some(old) = self.lead.as_ref().filter(goes_on) else {
            return;
        };
        if let Some(sounding) = self.scene.iter().find(|source| source.id == old.id) {
            lead.track.gain_db = sounding.track.gain_db;
        }
    }

    /// New setting: every source is decided again.
    pub(super) fn relevel(&mut self) {
        for index in 0..self.scene.len() {
            self.relevel_source(index);
        }
    }

    /// What follows has not begun: the queue around it may have changed.
    pub(super) fn relevel_waiting(&mut self) {
        let waiting = |source: &Source| self.waits_as_pick(&source.id);
        if let Some(index) = self.scene.iter().position(waiting) {
            self.relevel_source(index);
        }
    }

    fn relevel_source(&mut self, index: usize) {
        let id = &self.scene[index].id;
        let Some(song) = self.names.get(id).and_then(Piece::song) else {
            return;
        };
        let gain = self.level_anew(id, song);
        if gain != self.scene[index].track.gain_db {
            self.scene[index].track.gain_db = gain;
            self.dirty = true;
        }
    }

    fn level_anew(&self, id: &str, song: &Song) -> f32 {
        let loudness = match self.tuning.loudness {
            Loudness::Smart if self.in_its_album(id, song) => Loudness::Album,
            Loudness::Smart => Loudness::Track,
            set => set,
        };
        gain_db(song, loudness)
    }

    /// Whether `id` is what follows the song playing.
    fn waits_as_pick(&self, id: &str) -> bool {
        matches!(&self.pick, Pick::Ready(next) if next.id == id)
    }

    /// Whether the song before or after it in the queue belongs to it, as for transitions.
    fn in_its_album(&self, id: &str, song: &Song) -> bool {
        let picked = self.waits_as_pick(id);
        let key = match picked {
            true => self.follows,
            false => self.queue.playing(),
        };
        let entries = self.queue.entries();
        let index = key
            .and_then(|key| entries.iter().position(|entry| entry.key == key))
            .filter(|index| entries[*index].song.id == song.id);
        let (before, after) = match index {
            Some(index) => (
                index.checked_sub(1).map(|before| &entries[before].song),
                entries.get(index + 1).map(|after| &after.song),
            ),
            // The chooser's song, not in the queue yet: it comes after the one playing.
            None if picked => (self.lead.as_ref().map(|lead| &lead.song), None),
            None => (None, None),
        };
        before.is_some_and(|before| self.joined(before, song))
            || after.is_some_and(|after| self.joined(song, after))
    }

    /// By their numbers, or because the album's list said so as the transition was planned.
    fn joined(&self, a: &Song, b: &Song) -> bool {
        album_goes_on(a, b) || self.pairs.contains(&(a.id.clone(), b.id.clone()))
    }
}
