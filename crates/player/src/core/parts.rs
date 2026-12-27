//! The engine's sources of songs: the one source a song gets (`Core::source`, also for the
//! song playing and what follows), and a mode's own scene: several songs at once, each at
//! its level, looping or once, flat or at a place, through its own strip. Voices are parts
//! that loop, flat.

use klang_engine::{Ending, Source, Track};
use klang_navidrome::Song;

use super::{Core, Pause, Want, is_ambience};
use crate::settings::Loudness;
use crate::{Event, Part};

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
    pub(super) fn sing(&mut self, parts: Vec<Part>, fade_s: f32) {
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
            self.fetch(&part.song);
        }
        self.want = Want::Scene { parts, fade_s };
        self.parts_scene();
    }

    /// A source of `song`'s file; a file still being downloaded comes with its handle.
    pub(super) fn source(&self, id: &str, song: &Song, path: &std::path::Path) -> Source {
        let track = Track {
            id: song.id.clone(),
            path: path.to_path_buf(),
            gain_db: gain_db(song, self.tuning.loudness),
            length_s: None,
            growing: self.fetches.growing(&song.id),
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
            let Some(path) = self.fetches.path(&part.song.id).cloned() else {
                continue;
            };
            let id = self
                .sounding_id(&part.song)
                .unwrap_or_else(|| part.song.id.clone());
            self.names.insert(id.clone(), part.song.clone());
            let mut source = self.source(&id, &part.song, &path);
            source.gain = part.gain;
            source.start_s = part.start_s;
            source.ending = part.ending;
            source.place = part.place;
            source.strip = part.strip;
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
    pub(super) fn still_to_play(&mut self, parts: Vec<Part>) -> Vec<Part> {
        self.over
            .retain(|song| parts.iter().any(|part| &part.song.id == song));
        let mut kept: Vec<Part> = Vec::new();
        for part in parts {
            let twice = kept.iter().any(|other| other.song.id == part.song.id);
            let over = part.ending == Ending::Once && self.over.contains(&part.song.id);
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
            .any(|part| part.song.id == song.id && part.ending == Ending::Once);
        if !once {
            return;
        }
        parts.retain(|part| part.song.id != song.id);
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
            .filter(|part| self.fetches.path(&part.song.id).is_some())
            .max_by(|a, b| a.gain.total_cmp(&b.gain))
            .map(|part| part.song.clone());
        // An ambience is no song.
        let Some(song) = loudest.filter(|song| !is_ambience(&song.id)) else {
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
        Loudness::Track => gain.track_db.or(gain.album_db),
        Loudness::Album => gain.album_db.or(gain.track_db),
    };
    chosen.unwrap_or(0.0)
}
