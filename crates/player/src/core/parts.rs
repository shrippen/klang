//! The engine's sources of songs: the one source a song gets (`Core::source`, also for the
//! song playing and what follows), and a mode's own scene: several songs at once, each at
//! its level, looping or once, flat or at a place, through its own strip. Voices are parts
//! that loop, flat.

use klang_engine::{Ending, Source, Track};
use klang_navidrome::Song;

use super::next::waiting;
use super::{Core, Pause, Piece, ScenePart, Want};
use crate::Event;
use crate::settings::Loudness;

/// What a mode's scene kept from playing: it comes once the scene is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Owed {
    Nothing,
    /// The queue's entry with this key was asked for and on its way; what that was worth
    /// against a pause.
    Asked(u32, Pause),
    /// The song before ended, or was skipped: what follows it, and what that is worth against
    /// a pause. Already so before the scene came.
    Next(Pause),
}

/// What leaving a mode brings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Home {
    /// The queue's entry with this key, and what that is worth against a pause.
    Comes { key: u32, pause: Pause },
    /// Nothing new: a song that plays under the scene plays on, silence stays.
    Stays,
}

impl Core {
    /// The parts are wanted from now on; those not local yet join as they come.
    pub(super) fn sing(&mut self, parts: Vec<ScenePart>, fade_s: f32) {
        self.aside.undo = None;
        if let (Want::Single(song), Some(key)) = (&self.want, self.queue.playing())
            && self.coming()
            && !self.leads(&song.id)
        {
            let pause = match self.wake {
                true => Pause::End,
                false => Pause::Keep,
            };
            self.owed = Owed::Asked(key, pause);
        }
        if !matches!(self.want, Want::Scene { .. }) {
            self.before = Some(self.music());
        }
        self.drop_next();
        self.skip = false;
        self.wake = false;
        let parts = self.still_to_play(parts);
        for part in &parts {
            self.fetch(&part.piece);
        }
        self.want = Want::Scene { parts, fade_s };
        self.parts_scene();
    }

    /// A source of `piece`'s file; a file still being downloaded comes with its handle.
    pub(super) fn source(&self, id: &str, piece: &Piece, path: &std::path::Path) -> Source {
        let track = Track {
            id: piece.id().to_string(),
            path: path.to_path_buf(),
            gain_db: self.level_of(id, piece),
            length_s: None,
            growing: self.fetches.growing(piece.id()),
            stream: None,
        };
        Source::new(id, track)
    }

    /// The parts whose files are local. A part already sounding as a source keeps it,
    /// so nothing restarts, and moves or changes there. None local yet: what sounds stays.
    /// None wanted any more (all over, or an empty list): the parts glide out.
    pub(super) fn parts_scene(&mut self) {
        let Want::Scene { parts, fade_s } = &self.want else {
            return;
        };
        let (parts, fade_s) = (parts.clone(), *fade_s);
        if parts.is_empty() {
            return self.silence_parts(fade_s);
        }
        let mut sources = Vec::new();
        for part in parts {
            let Some(path) = self.fetches.path(part.piece.id()).cloned() else {
                continue;
            };
            let id = self
                .sounding_id(part.piece.id())
                .unwrap_or_else(|| part.piece.id().to_string());
            self.names.insert(id.clone(), part.piece.clone());
            // What lies before its start is not heard. One sounding already plays on: what
            // was heard of it stays.
            let sounds = |source: &Source| source.id == id && !waiting(source);
            if !self.scene.iter().any(sounds) {
                self.begun.entry(id.clone()).or_insert(part.start_s);
            }
            let mut source = self.source(&id, &part.piece, &path);
            source.gain = part.gain;
            source.start_s = part.start_s;
            source.ending = part.ending;
            source.place = part.place;
            source.strip = part.strip;
            // Taken over on its way back to its tempo or pitch: it goes on with that.
            let sounding = self.scene.iter().find(|sounding| sounding.id == id);
            source.way_back = sounding.and_then(|sounding| sounding.way_back);
            source.pitch_back = sounding.and_then(|sounding| sounding.pitch_back);
            sources.push(source);
        }
        if sources.is_empty() {
            return;
        }
        if self.ambient().is_some() {
            self.dip();
        }
        self.park();
        self.lead = None;
        self.parts = sources.iter().map(|source| source.id.clone()).collect();
        self.set_scene(sources, fade_s);
        self.tell_loudest();
    }

    /// What of `parts` is to play: each song once (the first part counts, one source per
    /// song), and no part that played once to its end while the mode kept listing it.
    /// A mode sends the same list again and again; left out once, a part plays anew.
    pub(super) fn still_to_play(&mut self, parts: Vec<ScenePart>) -> Vec<ScenePart> {
        self.over
            .retain(|id| parts.iter().any(|part| part.piece.id() == id));
        let mut kept: Vec<ScenePart> = Vec::new();
        for part in parts {
            let id = part.piece.id();
            let twice = kept.iter().any(|other| other.piece.id() == id);
            let over = part.ending == Ending::Once && self.over.iter().any(|over| over == id);
            if !twice && !over {
                kept.push(part);
            }
        }
        kept
    }

    /// The parts sounding glide out; a song playing is not theirs and plays on.
    fn silence_parts(&mut self, fade_s: f32) {
        if !self.parts_sound() {
            return;
        }
        self.parts.clear();
        self.loudest = None;
        self.set_scene(Vec::new(), fade_s);
    }

    /// The person paused: what was asked for before that waits in the pause.
    pub(super) fn paused(&mut self) {
        self.paused = true;
        self.call_off();
        self.hold_air();
        self.wakes = false;
        self.wake = false;
        if let Owed::Asked(_, pause) | Owed::Next(pause) = &mut self.owed {
            *pause = Pause::Keep;
        }
    }

    /// The scene is no longer wanted: a scene sent later starts afresh.
    pub(super) fn leave_scene(&mut self) {
        self.over.clear();
    }

    /// Some part of the scene sounds (or glides out).
    pub(super) fn parts_sound(&self) -> bool {
        self.scene
            .iter()
            .any(|source| self.parts.contains(&source.id))
    }

    /// A part that played once is over: it leaves the scene wanted, so it does not
    /// begin again when the scene is set anew.
    pub(super) fn part_ended(&mut self, id: &str) {
        if !self.parts.iter().any(|part| part == id) {
            return;
        }
        self.parts.retain(|part| part != id);
        let Some(song) = self.song(id) else {
            return;
        };
        let Want::Scene { parts, .. } = &mut self.want else {
            return;
        };
        // Only a part meant to play once is over; a voice gliding out is just gone.
        let once = parts
            .iter()
            .any(|part| part.piece.id() == song.id && part.ending == Ending::Once);
        if !once {
            return;
        }
        parts.retain(|part| part.piece.id() != song.id);
        self.over.push(song.id);
        self.tell_loudest();
    }

    /// The loudest part counts as the song playing; say so when it changes.
    fn tell_loudest(&mut self) {
        let Want::Scene { parts, .. } = &self.want else {
            return;
        };
        let loudest = parts
            .iter()
            .filter(|part| self.fetches.path(part.piece.id()).is_some())
            .max_by(|a, b| a.gain.total_cmp(&b.gain));
        // An ambience is no song.
        let Some(song) = loudest.and_then(|part| part.piece.song()).cloned() else {
            return;
        };
        if self.loudest.as_deref() == Some(song.id.as_str()) {
            return;
        }
        self.loudest = Some(song.id.clone());
        self.emit(Event::Playing(song));
    }
}

/// The ReplayGain correction for `song`; album gain falls back to track gain and back.
pub(super) fn gain_db(song: &Song, loudness: Loudness) -> f32 {
    let Some(gain) = song.gain.as_ref() else {
        return 0.0;
    };
    let chosen = match loudness {
        Loudness::Off => return 0.0,
        // `level` turns smart into one of the two.
        Loudness::Track | Loudness::Smart => gain.track_db.or(gain.album_db),
        Loudness::Album => gain.album_db.or(gain.track_db),
    };
    chosen.unwrap_or(0.0)
}
