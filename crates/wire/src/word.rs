//! The small choices inside messages, and QML's words for them.

use serde::{Deserialize, Serialize};

/// What follows a list that is played.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum After {
    /// Songs that sound alike.
    Next,
    /// Nothing: the music ends with the list.
    Stop,
}

impl After {
    /// QML's word; anything but "stop" goes on.
    pub fn parse(word: &str) -> After {
        match word {
            "stop" => After::Stop,
            _ => After::Next,
        }
    }
}

/// Whether the DJ may bring guests into a list the person puts on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Guests {
    Welcome,
    /// A mix or a mode chose the songs itself.
    Never,
}

impl Guests {
    /// QML's word; anything but "welcome" is "never".
    pub fn parse(word: &str) -> Guests {
        match word {
            "welcome" => Guests::Welcome,
            _ => Guests::Never,
        }
    }
}

/// Where songs added to the queue go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Spot {
    Next,
    End,
}

impl Spot {
    /// QML's word; anything but "next" is the end.
    pub fn parse(word: &str) -> Spot {
        match word {
            "next" => Spot::Next,
            _ => Spot::End,
        }
    }
}

/// What a mark or a radio is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum What {
    Song,
    Album,
    Artist,
}

impl What {
    /// QML's word; anything but "album" and "artist" is a song.
    pub fn parse(word: &str) -> What {
        match word {
            "album" => What::Album,
            "artist" => What::Artist,
            _ => What::Song,
        }
    }
}

/// A heart given or taken back, or stars (0 takes them back).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mark {
    Starred,
    Unstarred,
    Rated(u8),
}

/// The sleep timer's kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SleepKind {
    Off,
    After,
    Song,
}

impl SleepKind {
    /// QML's word; anything else is off.
    pub fn parse(word: &str) -> SleepKind {
        match word {
            "after" => SleepKind::After,
            "song" => SleepKind::Song,
            _ => SleepKind::Off,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Repeat {
    Off,
    One,
    All,
}

impl Repeat {
    /// QML's word; anything else is off.
    pub fn parse(word: &str) -> Repeat {
        match word {
            "one" => Repeat::One,
            "all" => Repeat::All,
            _ => Repeat::Off,
        }
    }
}

/// Which form of the window is asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Show {
    Window,
    /// The miniplayer; `at`: the click that asks for it, in screen coordinates.
    Mini {
        at: Option<(i32, i32)>,
    },
}

impl Show {
    /// QML's word for it.
    pub fn word(self) -> &'static str {
        match self {
            Show::Window => "window",
            Show::Mini { .. } => "mini",
        }
    }

    /// The click as `--at` takes it, "x,y"; empty without one.
    pub fn at(self) -> String {
        match self {
            Show::Mini { at: Some((x, y)) } => format!("{x},{y}"),
            _ => String::new(),
        }
    }
}

/// What klang's window is to the person.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Window {
    /// Until QML says otherwise: no notice for a window nobody has seen.
    #[default]
    Active,
    Inactive,
    /// The miniplayer: no song notice beside it, no "plays on" after it.
    Mini,
}

/// Whether the service sends the samples heard ([`crate::Wave`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Feed {
    #[default]
    Off,
    On,
}

/// What a load fetches, named as QML sees it (`loaded`'s `kind`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Kind {
    Catalog,
    Shelf,
    Album,
    History,
    Heard,
    OnDay,
    Diary,
    Describe,
    Find,
    Albums,
    Genres,
    Artist,
    Playlists,
    Playlist,
    Rules,
    ToPlaylist,
    Picks,
    Lately,
    Later,
    Unheard,
    Lyrics,
    AlbumNotes,
    Wave,
    WaveFine,
    Grid,
    Radio,
    Stations,
    Tune,
    Radios,
    Outputs,
    Way,
    Places,
    Place,
    FindPlaces,
    FindHeadphones,
    Kept,
    Smooth,
    Suggestions,
}

/// Every kind with its name as QML sees it.
const NAMES: [(Kind, &str); 38] = [
    (Kind::Catalog, "catalog"),
    (Kind::Shelf, "shelf"),
    (Kind::Album, "album"),
    (Kind::History, "history"),
    (Kind::Heard, "heard"),
    (Kind::OnDay, "onDay"),
    (Kind::Diary, "diary"),
    (Kind::Describe, "describe"),
    (Kind::Find, "find"),
    (Kind::Albums, "albums"),
    (Kind::Genres, "genres"),
    (Kind::Artist, "artist"),
    (Kind::Playlists, "playlists"),
    (Kind::Playlist, "playlist"),
    (Kind::Rules, "rules"),
    (Kind::ToPlaylist, "toPlaylist"),
    (Kind::Picks, "picks"),
    (Kind::Lately, "lately"),
    (Kind::Later, "later"),
    (Kind::Unheard, "unheard"),
    (Kind::Lyrics, "lyrics"),
    (Kind::AlbumNotes, "albumNotes"),
    (Kind::Wave, "wave"),
    (Kind::WaveFine, "waveFine"),
    (Kind::Grid, "grid"),
    (Kind::Radio, "radio"),
    (Kind::Stations, "stations"),
    (Kind::Tune, "tune"),
    (Kind::Radios, "radios"),
    (Kind::Outputs, "outputs"),
    (Kind::Way, "way"),
    (Kind::Places, "places"),
    (Kind::Place, "place"),
    (Kind::FindPlaces, "findPlaces"),
    (Kind::FindHeadphones, "findHeadphones"),
    (Kind::Kept, "kept"),
    (Kind::Smooth, "smooth"),
    (Kind::Suggestions, "suggestions"),
];

impl Kind {
    pub fn name(self) -> &'static str {
        let named = NAMES.iter().find(|(kind, _)| *kind == self);
        named.map_or("", |(_, name)| name)
    }
}

/// How a load ended.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Outcome {
    Ok,
    /// Ok, but nothing came.
    Empty,
    Failed(String),
    /// A newer load of the same kind took its place.
    Replaced,
}

impl Outcome {
    /// QML's word for it.
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Empty => "empty",
            Outcome::Failed(_) => "failed",
            Outcome::Replaced => "replaced",
        }
    }

    /// The error text of a failure; empty otherwise.
    pub fn reason(&self) -> &str {
        match self {
            Outcome::Failed(why) => why,
            _ => "",
        }
    }
}
