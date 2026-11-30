//! The voices: several songs at once, each looping at its level.

use klang_engine::Ending;

use super::{Core, Want};
use crate::Event;

impl Core {
    /// The voices whose files are local, each looping at its level. A voice already
    /// sounding as a source keeps it, so nothing restarts. None local yet: what sounds
    /// stays.
    pub(super) fn voices_scene(&mut self) {
        let Want::Voices { voices, fade_s } = &self.want else {
            return;
        };
        let (voices, fade_s) = (voices.clone(), *fade_s);
        let mut sources = Vec::new();
        for voice in voices {
            let Some(path) = self.fetches.path(&voice.song.id).cloned() else {
                continue;
            };
            let id = self
                .sounding_id(&voice.song)
                .unwrap_or_else(|| voice.song.id.clone());
            self.names.insert(id.clone(), voice.song.clone());
            let mut source = self.source(&id, &voice.song, &path);
            source.gain = voice.gain;
            source.start_s = voice.start_s;
            source.ending = Ending::Loop;
            sources.push(source);
        }
        if sources.is_empty() {
            return;
        }
        self.lead = None;
        self.set_scene(sources, fade_s);
        self.tell_loudest();
    }

    /// The loudest voice counts as the song playing; say so when it changes.
    fn tell_loudest(&mut self) {
        let Want::Voices { voices, .. } = &self.want else {
            return;
        };
        let loudest = voices
            .iter()
            .filter(|voice| self.fetches.path(&voice.song.id).is_some())
            .max_by(|a, b| a.gain.total_cmp(&b.gain))
            .map(|voice| voice.song.clone());
        let Some(song) = loudest else {
            return;
        };
        if self.loudest.as_deref() == Some(song.id.as_str()) {
            return;
        }
        self.loudest = Some(song.id.clone());
        self.emit(Event::Playing(song));
    }
}
