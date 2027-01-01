//! The messages. Externally tagged, so that finished JSON can ride along unread.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::word::{
    After, Feed, FullScreen, Guests, Kind, Mark, Outcome, Repeat, Show, SleepKind, Spot, WayBy,
    What, Window,
};

/// JSON that is finished text already: embedded as it is, not escaped again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Json(Box<RawValue>);

impl Json {
    /// `text` as it is; `null` if it is no JSON.
    pub fn new(text: String) -> Json {
        // A line break between tokens would end the message's line.
        let text = match text.contains('\n') {
            true => text.replace('\n', " "),
            false => text,
        };
        let raw = RawValue::from_string(text).unwrap_or_else(|_| RawValue::NULL.to_owned());
        Json(raw)
    }

    pub fn text(&self) -> &str {
        self.0.get()
    }
}

impl PartialEq for Json {
    fn eq(&self, other: &Json) -> bool {
        self.text() == other.text()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToService {
    Do(Command),
    Ask {
        id: u32,
        query: Query,
    },
    /// The answer to `Update::Raise`: this window is open and has come to the front.
    Raised,
    /// From the served window to a service of an older `PROTOCOL`: end, and leave the note
    /// for the next one. Every version must read it, so its spelling never changes.
    MakeWay,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToWindow {
    /// The first message to a window that is served, before how things are. Every version
    /// must read its `protocol`: the shape never changes, fields may join.
    Welcome {
        protocol: u32,
    },
    /// Another window is open and has come to the front: this one ends. Also a window of
    /// another version hears it, so its spelling never changes.
    Taken,
    Reply {
        id: u32,
        reply: Reply,
    },
    Update(Update),
}

/// What needs no answer. What it changes comes back as updates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    /// A window asks for the music: connects if that has not happened.
    Start,
    /// Connects anew, also what plays stops.
    Reconnect,
    /// Nobody waits for the listening history `id` any more: its load stops.
    DropHistory {
        id: i32,
    },
    ConnectHaptik,
    /// Of the Milkdrop preset collection.
    Presets(Collection),
    SetSetting {
        key: String,
        /// JSON text, as QML gave it; may be a password: never logged.
        value: String,
    },
    /// Changes to what each output device has its own, meant for `device` (`sound-of` as
    /// the window saw it, none for none): all of them, or none where another is there.
    SetSound {
        device: Option<String>,
        /// (key, JSON text).
        changes: Vec<(String, String)>,
    },
    SetWindow(Window),
    SetFullScreen(FullScreen),
    /// A display wants `Update::Wave`, or none does any more.
    Wave(Feed),
    /// A page draws the head and wants `Update::Head`, or none does any more.
    HeadFeed(Feed),
    /// Answered by `Update::Cover`, at once if the picture is there.
    Cover {
        id: String,
        size: i32,
    },
    Mark {
        what: What,
        id: String,
        mark: Mark,
    },
    NoteLater {
        id: String,
    },
    UnnoteLater {
        id: String,
    },
    /// Keeps a station of the list of the world's radios.
    KeepStation {
        id: String,
    },
    DropStation {
        id: String,
    },
    /// The person's order of the server's internet radios.
    OrderRadios {
        ids: Vec<String>,
    },
    /// The same of the stations kept.
    OrderKept {
        ids: Vec<String>,
    },
    Play(Play),
    Transport(Transport),
    Queue(Change),
    /// Ends klang: the window is told to close, the service ends.
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Collection {
    Fetch,
    Stop,
}

/// Music put on, and what follows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Play {
    List {
        ids: Vec<String>,
        #[serde(deserialize_with = "number")]
        fade: f64,
        after: After,
    },
    From {
        ids: Vec<String>,
        at: usize,
        after: After,
        guests: Guests,
    },
    Follow {
        ids: Vec<String>,
    },
    FadeTo {
        id: String,
        #[serde(deserialize_with = "number")]
        fade: f64,
    },
    Scene {
        parts: Vec<Value>,
        #[serde(deserialize_with = "number")]
        fade: f64,
    },
    /// Ends a mode's scene or ambience; a station stays.
    ToQueue {
        #[serde(deserialize_with = "number")]
        fade: f64,
    },
    /// Leaves the internet radio for the queue.
    LeaveLive,
    Ambience {
        mode: String,
        #[serde(deserialize_with = "number")]
        fade: f64,
    },
    Sleep {
        kind: SleepKind,
        #[serde(deserialize_with = "number")]
        minutes: f64,
    },
}

/// The buttons of playback, and going back to what played.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Transport {
    Pause,
    Resume,
    Stop,
    /// Opens the chosen output anew.
    Reopen,
    /// Where the listener's head looks now is the front.
    CentreHead,
    /// Trying the head tracking, and finding its middle.
    Head {
        wish: HeadWish,
    },
    Seek {
        #[serde(deserialize_with = "number")]
        seconds: f64,
    },
    /// The songs' tempo in percent; the player takes the nearest step it offers.
    Tempo {
        percent: u16,
    },
    TakeUp {
        id: u32,
    },
    Undo,
    Forget {
        id: u32,
    },
    Jump {
        key: u32,
    },
    Skip,
    Back,
}

/// What the person asks of the head tracking beside switching it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadWish {
    /// Watch the head, also with no music and while following is off.
    Test,
    /// The test and calibrating are over.
    Done,
    Calibrate,
    /// Forget the middle of the camera.
    Reset,
}

/// A change to the queue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Shuffle,
    Repeat(Repeat),
    Add { ids: Vec<String>, spot: Spot },
    Move { key: u32, before: Option<u32> },
    Remove { key: u32 },
    Clear,
}

/// What a page asks to be loaded or written; answered with the id of its report.
///
/// An untagged group does not show on the wire: `Load::Past(Past::Diary { .. })` is `"Diary"` with its fields.
/// So a name must not stand in two groups, and the untagged variants come last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Load {
    Describe {
        text: String,
        count: usize,
    },
    Find {
        text: String,
        count: usize,
    },
    Genres,
    Artist {
        id: String,
    },
    /// Up to `count` songs from one end to the other, both among them.
    Way {
        from: WayEnd,
        to: WayEnd,
        count: usize,
        /// Left out for AudioMuse, as before there was a choice.
        #[serde(default, skip_serializing_if = "WayBy::is_audiomuse")]
        by: WayBy,
    },
    Lyrics {
        id: String,
    },
    AlbumNotes {
        id: String,
    },
    Albums(Shelves),
    Write(Write),
    #[serde(untagged)]
    Local(Local),
    #[serde(untagged)]
    BySound(BySound),
    #[serde(untagged)]
    Past(Past),
    #[serde(untagged)]
    Lists(Lists),
    #[serde(untagged)]
    WorkedOut(WorkedOut),
    #[serde(untagged)]
    Endless(Endless),
}

impl Load {
    /// The kind its report carries.
    pub fn kind(&self) -> Kind {
        match self {
            Load::Describe { .. } => Kind::Describe,
            Load::Find { .. } => Kind::Find,
            Load::Genres => Kind::Genres,
            Load::Artist { .. } => Kind::Artist,
            Load::Way { .. } => Kind::Way,
            Load::Lyrics { .. } => Kind::Lyrics,
            Load::AlbumNotes { .. } => Kind::AlbumNotes,
            Load::Albums(shelves) => shelves.kind(),
            Load::Write(_) => Kind::ToPlaylist,
            Load::Local(local) => local.kind(),
            Load::BySound(_) => Kind::Catalog,
            Load::Past(past) => past.kind(),
            Load::Lists(lists) => lists.kind(),
            Load::WorkedOut(wanted) => wanted.kind(),
            Load::Endless(endless) => endless.kind(),
        }
    }
}

/// What is asked of this computer and OPRA, without the music server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Local {
    /// The sound cards to choose from.
    Outputs,
    /// The headphones of OPRA that fit `text`, with their profiles.
    FindHeadphones { text: String },
}

impl Local {
    fn kind(&self) -> Kind {
        match self {
            Local::Outputs => Kind::Outputs,
            Local::FindHeadphones { .. } => Kind::FindHeadphones,
        }
    }
}

/// Songs placed by how they sound, into the catalog.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BySound {
    Catalog {
        count: usize,
    },
    /// The same, with the song `id` among them.
    CatalogWith {
        count: usize,
        id: String,
    },
    Sounds {
        ids: Vec<String>,
    },
}

/// What klang's listening log answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Past {
    /// Hours per year and album; `years` are the window's calendar years, `[from, to)`.
    History { years: Vec<(i64, i64)> },
    /// What was heard from `from` up to `to`, Unix seconds, with the `named` best
    /// songs, artists and albums.
    Heard { from: i64, to: i64, named: usize },
    /// The same for each of `spans` (from, to): one day of earlier years.
    OnDay {
        spans: Vec<(i64, i64)>,
        named: usize,
    },
    /// The history day by day; `spans` are the days as `(from, to)`, newest first.
    Diary { spans: Vec<(i64, i64)> },
}

impl Past {
    fn kind(&self) -> Kind {
        match self {
            Past::History { .. } => Kind::History,
            Past::Heard { .. } => Kind::Heard,
            Past::OnDay { .. } => Kind::OnDay,
            Past::Diary { .. } => Kind::Diary,
        }
    }
}

/// The loads about playlists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lists {
    Playlists,
    Playlist {
        id: String,
    },
    /// The rules of a smart playlist; without an id, of one to be made.
    Rules {
        id: Option<String>,
    },
    /// Plays the songs of a playlist in an order where each leads into the next.
    Smooth {
        id: String,
    },
    /// Songs that would fit the playlist, by those added to it last.
    Suggest {
        id: String,
    },
}

impl Lists {
    fn kind(&self) -> Kind {
        match self {
            Lists::Playlists => Kind::Playlists,
            Lists::Playlist { .. } => Kind::Playlist,
            Lists::Rules { .. } => Kind::Rules,
            Lists::Smooth { .. } => Kind::Smooth,
            Lists::Suggest { .. } => Kind::Suggestions,
        }
    }
}

/// What klang works out from a song's whole file: its bar grid or its waveform.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WorkedOut {
    Wave { id: String },
    WaveFine { id: String },
    Grid { id: String },
}

impl WorkedOut {
    fn kind(&self) -> Kind {
        match self {
            WorkedOut::Wave { .. } => Kind::Wave,
            WorkedOut::WaveFine { .. } => Kind::WaveFine,
            WorkedOut::Grid { .. } => Kind::Grid,
        }
    }
}

/// Music that goes on by itself: a radio, or a station and the list of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Endless {
    Radio {
        what: What,
        id: String,
    },
    /// The stations there are.
    Stations,
    /// Plays the station with this id.
    Tune {
        id: String,
    },
    /// The internet radios the server keeps, without their addresses.
    Radios,
    /// Plays the internet radio with this id; its report is of the kind `tune`.
    TuneLive {
        id: String,
    },
    /// The places of the world's internet radios (Radio Browser).
    Places,
    /// The stations of one of these places.
    Place {
        id: String,
    },
    /// Plays a station of these places; its report is of the kind `tune`.
    TuneStation {
        id: String,
    },
    /// The places and stations of the list that hold every word of `text`.
    FindPlaces {
        text: String,
    },
    /// The stations the person keeps.
    KeptStations,
}

impl Endless {
    fn kind(&self) -> Kind {
        match self {
            Endless::Radio { .. } => Kind::Radio,
            Endless::Stations => Kind::Stations,
            Endless::Tune { .. } => Kind::Tune,
            Endless::Radios => Kind::Radios,
            Endless::TuneLive { .. } | Endless::TuneStation { .. } => Kind::Tune,
            Endless::Places => Kind::Places,
            Endless::Place { .. } => Kind::Place,
            Endless::FindPlaces { .. } => Kind::FindPlaces,
            Endless::KeptStations => Kind::Kept,
        }
    }
}

impl Shelves {
    fn kind(&self) -> Kind {
        match self {
            Shelves::Shelf { .. } => Kind::Shelf,
            Shelves::One { .. } => Kind::Album,
            Shelves::Page { .. } => Kind::Albums,
            Shelves::Picks => Kind::Picks,
            Shelves::Unheard { .. } => Kind::Unheard,
            Shelves::Lately { .. } => Kind::Lately,
            Shelves::Later => Kind::Later,
        }
    }
}

/// The loads that bring albums.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shelves {
    Shelf {
        order: String,
        count: usize,
    },
    One {
        id: String,
    },
    Page {
        order: String,
        count: usize,
        offset: usize,
    },
    Picks,
    Unheard {
        count: usize,
    },
    Lately {
        count: usize,
    },
    Later,
}

/// Where a way begins or ends: a song, or the most played one of an album or artist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WayEnd {
    pub what: What,
    pub id: String,
}

/// A write to a playlist; it ends as a load does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Write {
    Add {
        id: String,
        ids: Vec<String>,
    },
    New {
        name: String,
        ids: Vec<String>,
    },
    Rename {
        id: String,
        name: String,
    },
    Delete {
        id: String,
    },
    Remove {
        id: String,
        index: usize,
        song: String,
    },
    /// A smart playlist of `rules` (klang's JSON of them): new without an id, else changed.
    SaveRules {
        id: Option<String>,
        name: String,
        rules: String,
    },
    Move {
        id: String,
        from: usize,
        to: usize,
        song: String,
    },
}

/// What the window waits for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Query {
    Load(Load),
    /// The settings as they are.
    Settings,
    /// The ids of the albums put aside.
    LaterIds,
    Nearest {
        #[serde(deserialize_with = "number")]
        valence: f64,
        #[serde(deserialize_with = "number")]
        energy: f64,
        skip: Vec<String>,
    },
    NearestMany {
        #[serde(deserialize_with = "number")]
        valence: f64,
        #[serde(deserialize_with = "number")]
        energy: f64,
        #[serde(deserialize_with = "number")]
        bpm: f64,
        count: usize,
        skip: Vec<String>,
    },
    ByTempo {
        #[serde(deserialize_with = "number")]
        bpm: f64,
        skip: Vec<String>,
    },
    BridgePath {
        from: String,
        to: String,
        steps: usize,
    },
    FillPlan {
        #[serde(deserialize_with = "number")]
        seconds: f64,
        arc: Vec<f32>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Id(i32),
    Text(String),
    Json(Json),
}

/// The JSON properties of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Property {
    Player(Live),
    Library(Found),
    Page(Page),
}

/// What says how things are now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Live {
    Status,
    Queue,
    Begun,
    Marks,
    Connection,
    Settings,
    /// How fetching the Milkdrop presets stands.
    Presets,
}

/// What the loads of songs, albums and artists bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Found {
    Catalog,
    Shelf,
    History,
    Described,
    Found,
    Albums,
    Genres,
    Artist,
    Way,
}

/// What the loads of single pages bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Playlists,
    Playlist,
    Rules,
    Picks,
    Lately,
    Later,
    LaterIds,
    Unheard,
    Heard,
    OnDay,
    Diary,
    Lyrics,
    Wave,
    WaveFine,
    Grid,
    AlbumNotes,
    Stations,
    Radios,
    Outputs,
    Places,
    Place,
    /// What `FindPlaces` found.
    PlaceHits,
    /// What `FindHeadphones` found.
    Headphones,
    /// The stations kept.
    Kept,
    /// Songs that would fit a playlist.
    Suggestions,
}

/// How the music sounds now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Levels {
    #[serde(deserialize_with = "number")]
    pub level: f64,
    #[serde(deserialize_with = "number")]
    pub low: f64,
    #[serde(deserialize_with = "number")]
    pub mid: f64,
    #[serde(deserialize_with = "number")]
    pub high: f64,
    /// All beats so far: a level left out loses none.
    pub beats: i32,
    pub spectrum: Json,
}

/// The samples heard last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wave {
    /// Frames a second.
    pub rate: u32,
    /// Left and right in turn, full scale being `i16::MAX`.
    pub samples: Vec<i16>,
}

/// What the service tells on its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Update {
    Set {
        property: Property,
        value: Json,
    },
    Levels(Levels),
    /// How the head turns what is heard, in degrees to the right.
    Head {
        yaw: f64,
    },
    /// Only while the window asked with `Command::Wave`.
    Wave(Wave),
    /// The last thing that went wrong; empty: all is well.
    Trouble(String),
    /// How the haptics' connect went: the `haptik` part of `connection`.
    Haptik(Json),
    /// A load ended: its one report.
    Loaded {
        id: i32,
        kind: Kind,
        outcome: Outcome,
    },
    /// A cover load ended: `url` is "" when it failed.
    Cover {
        id: String,
        size: u32,
        url: String,
    },
    Ready {
        ready: bool,
        muse: bool,
    },
    /// The window should come to the front; with Wayland's activation token, if the click
    /// that asks for it brought one.
    Raise {
        token: Option<String>,
        show: Show,
    },
    Quit,
}

/// JSON has no NaN: it is written as `null` and read back as NaN.
fn number<'de, D: Deserializer<'de>>(from: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(from)?.unwrap_or(f64::NAN))
}
