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

/// Who is asked for a way from one song to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum WayBy {
    /// AudioMuse-AI itself: by how the songs sound.
    #[default]
    AudioMuse,
    /// Navidrome's `findSonicPath`: what it goes by is its plugin's choice.
    Navidrome,
}

impl WayBy {
    /// QML's word; anything but "navidrome" is "audiomuse".
    pub fn parse(word: &str) -> WayBy {
        match word {
            "navidrome" => WayBy::Navidrome,
            _ => WayBy::AudioMuse,
        }
    }

    pub(crate) fn is_audiomuse(&self) -> bool {
        *self == WayBy::AudioMuse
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

/// Whether the window's full screen is open: while it is and music plays, the screen stays on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum FullScreen {
    Open,
    #[default]
    Closed,
}

/// Whether the service sends the samples heard ([`crate::Wave`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Feed {
    #[default]
    Off,
    On,
}

/// Whether only the load of a kind asked last counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Counts {
    /// A mode may have several on their way.
    Each,
    /// A page asks anew at every letter typed, and an older answer may come in later.
    Last,
}

/// The kinds of load, one row each: the variant, QML's name, which answers count.
macro_rules! kinds {
    ($($kind:ident $name:literal $counts:ident;)+) => {
        /// What a load fetches, named as QML sees it (`loaded`'s `kind`).
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
        pub enum Kind {
            $($kind,)+
        }

        impl Kind {
            /// Every kind, in the table's order.
            pub const ALL: &[Kind] = &[$(Kind::$kind,)+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Kind::$kind => $name,)+
                }
            }

            pub fn counts(self) -> Counts {
                match self {
                    $(Kind::$kind => Counts::$counts,)+
                }
            }
        }
    };
}

kinds! {
    Catalog "catalog" Each;
    Shelf "shelf" Each;
    Album "album" Each;
    History "history" Last;
    Heard "heard" Last;
    OnDay "onDay" Last;
    Diary "diary" Last;
    Describe "describe" Each;
    Find "find" Last;
    Albums "albums" Last;
    Genres "genres" Last;
    Artist "artist" Last;
    Playlists "playlists" Last;
    Playlist "playlist" Last;
    Rules "rules" Last;
    ToPlaylist "toPlaylist" Each;
    Picks "picks" Last;
    Lately "lately" Last;
    Later "later" Last;
    Unheard "unheard" Last;
    Lyrics "lyrics" Last;
    AlbumNotes "albumNotes" Last;
    Wave "wave" Last;
    WaveFine "waveFine" Each;
    Grid "grid" Last;
    Radio "radio" Last;
    Stations "stations" Last;
    Tune "tune" Last;
    Radios "radios" Last;
    Outputs "outputs" Last;
    Way "way" Last;
    Places "places" Last;
    Place "place" Last;
    FindPlaces "findPlaces" Last;
    FindHeadphones "findHeadphones" Last;
    Kept "kept" Last;
    Smooth "smooth" Last;
    Suggestions "suggestions" Last;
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
