//! What plays: a song of the library, or a mode's own sound, which is no song and is never
//! heard, told or shown as one.

use klang_engine::Ending;
use klang_navidrome::{InternetRadio, Song};

use super::Core;
use super::next::waiting;
use crate::{Part, Place, Strip};

/// Keeps a sound's source and file keys apart from the ids of songs: `ambience:<mode>`.
const AMBIENCE_KEY: &str = "ambience:";
/// The same for a station: `live:<id>`.
const LIVE_KEY: &str = "live:";

// One value per message; a box would only add a step for every reader.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Piece {
    Song(Song),
    /// A mode's ambience, rendered from the mode's name instead of fetched.
    Ambience {
        mode: String,
        key: String,
    },
    /// An internet radio station: no song, no file, no end.
    Live {
        radio: InternetRadio,
        key: String,
    },
}

impl Piece {
    pub(crate) fn ambience(mode: &str) -> Piece {
        Piece::Ambience {
            mode: mode.to_string(),
            key: format!("{AMBIENCE_KEY}{mode}"),
        }
    }

    pub(super) fn live(radio: &InternetRadio) -> Piece {
        Piece::Live {
            radio: radio.clone(),
            key: format!("{LIVE_KEY}{}", radio.id),
        }
    }

    /// What its file and its sources are known by.
    pub(crate) fn id(&self) -> &str {
        match self {
            Piece::Song(song) => &song.id,
            Piece::Ambience { key, .. } | Piece::Live { key, .. } => key,
        }
    }

    /// The song, for what only songs get: history, the status, voices, the listening log.
    pub(crate) fn song(&self) -> Option<&Song> {
        match self {
            Piece::Song(song) => Some(song),
            Piece::Ambience { .. } | Piece::Live { .. } => None,
        }
    }

    /// The mode whose ambience this is.
    pub(super) fn mode(&self) -> Option<&str> {
        match self {
            Piece::Song(_) | Piece::Live { .. } => None,
            Piece::Ambience { mode, .. } => Some(mode),
        }
    }
}

/// A [`Part`] of the wanted scene: a mode's song, or its sound.
#[derive(Debug, Clone)]
pub(super) struct ScenePart {
    pub(super) piece: Piece,
    pub(super) gain: f32,
    pub(super) start_s: f64,
    pub(super) ending: Ending,
    pub(super) place: Place,
    pub(super) strip: Strip,
}

impl ScenePart {
    /// The mode's sound: looping and flat, as loud as it was made.
    pub(super) fn ambience(mode: &str) -> ScenePart {
        ScenePart {
            piece: Piece::ambience(mode),
            gain: 1.0,
            start_s: 0.0,
            ending: Ending::Loop,
            place: Place::Flat,
            strip: Strip::default(),
        }
    }
}

impl From<Part> for ScenePart {
    fn from(part: Part) -> ScenePart {
        ScenePart {
            piece: Piece::Song(part.song),
            gain: part.gain,
            start_s: part.start_s,
            ending: part.ending,
            place: part.place,
            strip: part.strip,
        }
    }
}

/// Source ids, and what each of them plays.
impl Core {
    /// A new source id for `song`.
    pub(super) fn name(&mut self, song: &Song) -> String {
        self.takes += 1;
        let id = format!("{}#{}", song.id, self.takes);
        self.names.insert(id.clone(), Piece::Song(song.clone()));
        id
    }

    /// The id of a source in the scene playing the file `track`, if one sounds.
    pub(super) fn sounding_id(&self, track: &str) -> Option<String> {
        self.scene
            .iter()
            .find(|source| source.track.id == track && !waiting(source))
            .map(|source| source.id.clone())
    }

    /// The song source `id` plays, if it plays one.
    pub(super) fn song(&self, id: &str) -> Option<Song> {
        self.names.get(id).and_then(Piece::song).cloned()
    }
}
