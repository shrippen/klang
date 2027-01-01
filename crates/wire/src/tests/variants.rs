//! Which variants the messages of `messages.rs` hold. Each enum's `match` is exhaustive, so
//! a new variant does not compile until it is listed here, and once listed the test wants a
//! message with it.

use std::collections::HashSet;

use crate::*;

/// Names like `Play::Sleep`.
pub(super) type Seen = HashSet<&'static str>;

pub(super) trait Variants {
    /// Notes this value's variant and those inside it.
    fn note(&self, seen: &mut Seen);
}

/// One row per variant: its pattern, then `:` and the bindings that hold further enums.
macro_rules! variants {
    ($($type:ident {
        $($variant:ident $(($($tuple:pat),+))? $({$($fields:tt)*})? $(: $($inner:ident)+)?;)+
    })+) => {
        $(impl Variants for $type {
            fn note(&self, seen: &mut Seen) {
                match self {
                    $($type::$variant $(($($tuple),+))? $({$($fields)*})? => {
                        seen.insert(concat!(stringify!($type), "::", stringify!($variant)));
                        $($($inner.note(seen);)+)?
                    })+
                }
            }
        })+

        /// Every variant listed.
        pub(super) const ALL: &[&str] = &[
            $($(concat!(stringify!($type), "::", stringify!($variant)),)+)+
        ];
    };
}

impl Variants for WayEnd {
    fn note(&self, seen: &mut Seen) {
        let WayEnd { what, id: _ } = self;
        what.note(seen);
    }
}

// `Kind` is not here: `Kind::ALL` lists it, and `messages.rs` reports each.
variants! {
    ToService {
        Do(it): it;
        Ask { query, .. }: query;
        Raised;
        MakeWay;
    }
    ToWindow {
        Welcome { .. };
        Taken;
        Reply { reply, .. }: reply;
        Update(it): it;
    }
    Command {
        Start;
        Reconnect;
        DropHistory { .. };
        ConnectHaptik;
        Presets(it): it;
        SetSetting { .. };
        SetSound { .. };
        SetWindow(it): it;
        SetFullScreen(it): it;
        Wave(it): it;
        HeadFeed(it): it;
        Cover { .. };
        Mark { what, mark, .. }: what mark;
        NoteLater { .. };
        UnnoteLater { .. };
        KeepStation { .. };
        DropStation { .. };
        OrderRadios { .. };
        OrderKept { .. };
        Play(it): it;
        Transport(it): it;
        Queue(it): it;
        Quit;
    }
    Collection {
        Fetch;
        Stop;
    }
    Play {
        List { after, .. }: after;
        From { after, guests, .. }: after guests;
        Follow { .. };
        FadeTo { .. };
        Scene { .. };
        ToQueue { .. };
        LeaveLive;
        Ambience { .. };
        Sleep { kind, .. }: kind;
    }
    Transport {
        Pause;
        Resume;
        Stop;
        Reopen;
        CentreHead;
        Head { wish }: wish;
        Seek { .. };
        Tempo { .. };
        TakeUp { .. };
        Undo;
        Forget { .. };
        Jump { .. };
        Skip;
        Back;
    }
    HeadWish {
        Test;
        Done;
        Calibrate;
        Reset;
    }
    Change {
        Shuffle;
        Repeat(it): it;
        Add { spot, .. }: spot;
        Move { .. };
        Remove { .. };
        Clear;
    }
    Query {
        Load(it): it;
        Settings;
        LaterIds;
        Nearest { .. };
        NearestMany { .. };
        ByTempo { .. };
        BridgePath { .. };
        FillPlan { .. };
    }
    Load {
        Describe { .. };
        Find { .. };
        Genres;
        Artist { .. };
        Way { from, to, by, .. }: from to by;
        Lyrics { .. };
        AlbumNotes { .. };
        Albums(it): it;
        Write(it): it;
        Local(it): it;
        BySound(it): it;
        Past(it): it;
        Lists(it): it;
        WorkedOut(it): it;
        Endless(it): it;
    }
    Local {
        Outputs;
        FindHeadphones { .. };
    }
    BySound {
        Catalog { .. };
        CatalogWith { .. };
        Sounds { .. };
    }
    Past {
        History { .. };
        Heard { .. };
        OnDay { .. };
        Diary { .. };
    }
    Lists {
        Playlists;
        Playlist { .. };
        Rules { .. };
        Smooth { .. };
        Suggest { .. };
    }
    WorkedOut {
        Wave { .. };
        WaveFine { .. };
        Grid { .. };
    }
    Endless {
        Radio { what, .. }: what;
        Stations;
        Tune { .. };
        Radios;
        TuneLive { .. };
        Places;
        Place { .. };
        TuneStation { .. };
        FindPlaces { .. };
        KeptStations;
    }
    Shelves {
        Shelf { .. };
        One { .. };
        Page { .. };
        Picks;
        Unheard { .. };
        Lately { .. };
        Later;
    }
    Write {
        Add { .. };
        New { .. };
        Rename { .. };
        Delete { .. };
        Remove { .. };
        SaveRules { .. };
        Move { .. };
    }
    Reply {
        Id(_);
        Text(_);
        Json(_);
    }
    Update {
        Set { property, .. }: property;
        Levels(_);
        Head { .. };
        Wave(_);
        Trouble(_);
        Haptik(_);
        Loaded { outcome, .. }: outcome;
        Cover { .. };
        Ready { .. };
        Raise { show, .. }: show;
        Quit;
    }
    Property {
        Player(it): it;
        Library(it): it;
        Page(it): it;
    }
    Live {
        Status;
        Queue;
        Begun;
        Marks;
        Connection;
        Settings;
        Presets;
    }
    Found {
        Catalog;
        Shelf;
        History;
        Described;
        Found;
        Albums;
        Genres;
        Artist;
        Way;
    }
    Page {
        Playlists;
        Playlist;
        Rules;
        Picks;
        Lately;
        Later;
        LaterIds;
        Unheard;
        Heard;
        OnDay;
        Diary;
        Lyrics;
        Wave;
        WaveFine;
        Grid;
        AlbumNotes;
        Stations;
        Radios;
        Outputs;
        Places;
        Place;
        PlaceHits;
        Headphones;
        Kept;
        Suggestions;
    }
    After {
        Next;
        Stop;
    }
    Guests {
        Welcome;
        Never;
    }
    Spot {
        Next;
        End;
    }
    WayBy {
        AudioMuse;
        Navidrome;
    }
    What {
        Song;
        Album;
        Artist;
    }
    Mark {
        Starred;
        Unstarred;
        Rated(_);
    }
    SleepKind {
        Off;
        After;
        Song;
    }
    Repeat {
        Off;
        One;
        All;
    }
    Show {
        Window;
        Mini { .. };
    }
    Window {
        Active;
        Inactive;
        Mini;
    }
    FullScreen {
        Open;
        Closed;
    }
    Feed {
        Off;
        On;
    }
    Outcome {
        Ok;
        Empty;
        Failed(_);
        Replaced;
    }
}
