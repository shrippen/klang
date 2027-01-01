//! One message of every sort, in the order of `fixtures/protocol-<PROTOCOL>.yaml`.

use serde_json::json;

use crate::*;

pub(super) fn to_service() -> Vec<ToService> {
    let mut messages: Vec<ToService> = commands().into_iter().map(ToService::Do).collect();
    let asks = queries().into_iter().zip(1..);
    messages.extend(asks.map(|(query, id)| ToService::Ask { id, query }));
    messages.extend([ToService::Raised, ToService::MakeWay]);
    messages
}

pub(super) fn to_window() -> Vec<ToWindow> {
    let replies = [Reply::Id(7), Reply::Text(text()), Reply::Json(value())];
    let mut messages: Vec<ToWindow> = replies
        .into_iter()
        .map(|reply| ToWindow::Reply { id: 1, reply })
        .collect();
    messages.extend(updates().into_iter().map(ToWindow::Update));
    messages.extend([ToWindow::Welcome { protocol: 1 }, ToWindow::Taken]);
    messages
}

fn text() -> String {
    "a\n\"b\"".into()
}

fn ids() -> Vec<String> {
    vec![text(), "c".into()]
}

fn commands() -> Vec<Command> {
    let id = text;
    [
        Command::Start,
        Command::Reconnect,
        Command::DropHistory { id: 7 },
        Command::ConnectHaptik,
        Command::Presets(Collection::Fetch),
        Command::Presets(Collection::Stop),
        Command::SetSound {
            device: Some("sink:example".into()),
            changes: vec![("dsp.preamp-db".into(), "-3.0".into())],
        },
        Command::SetSetting {
            key: id(),
            value: "0.5".into(),
        },
        Command::SetWindow(Window::Inactive),
        Command::Wave(Feed::On),
        Command::Cover { id: id(), size: 64 },
        Command::Mark {
            what: What::Artist,
            id: id(),
            mark: Mark::Rated(3),
        },
        Command::NoteLater { id: id() },
        Command::UnnoteLater { id: id() },
        Command::KeepStation { id: id() },
        Command::DropStation { id: id() },
        Command::Play(Play::Follow { ids: ids() }),
        Command::Transport(Transport::Pause),
        Command::OrderRadios { ids: ids() },
        Command::OrderKept { ids: ids() },
        Command::SetWindow(Window::Active),
        Command::SetWindow(Window::Mini),
        Command::Wave(Feed::Off),
        Command::SetFullScreen(FullScreen::Open),
        Command::SetFullScreen(FullScreen::Closed),
        Command::Mark {
            what: What::Song,
            id: id(),
            mark: Mark::Starred,
        },
        Command::Mark {
            what: What::Album,
            id: id(),
            mark: Mark::Unstarred,
        },
        Command::Quit,
    ]
    .into_iter()
    .chain(plays().into_iter().map(Command::Play))
    .chain(transports().into_iter().map(Command::Transport))
    .chain(changes().into_iter().map(Command::Queue))
    .collect()
}

fn plays() -> Vec<Play> {
    let id = text;
    vec![
        Play::List {
            ids: ids(),
            fade: 1.5,
            after: After::Stop,
        },
        Play::From {
            ids: ids(),
            at: 1,
            after: After::Next,
            guests: Guests::Welcome,
        },
        Play::FadeTo {
            id: id(),
            fade: 0.0,
        },
        Play::Scene {
            parts: vec![json!({"gain": 0.5, "id": "a"})],
            fade: 2.0,
        },
        Play::ToQueue { fade: 1.0 },
        Play::LeaveLive,
        Play::From {
            ids: ids(),
            at: 0,
            after: After::Stop,
            guests: Guests::Never,
        },
        Play::Sleep {
            kind: SleepKind::Song,
            minutes: 0.0,
        },
        Play::Sleep {
            kind: SleepKind::Off,
            minutes: 0.0,
        },
        Play::Ambience {
            mode: "feuer".into(),
            fade: 1.5,
        },
        Play::Sleep {
            kind: SleepKind::After,
            minutes: 15.0,
        },
    ]
}

fn transports() -> Vec<Transport> {
    vec![
        Transport::Resume,
        Transport::Stop,
        Transport::Reopen,
        Transport::Seek { seconds: 12.5 },
        Transport::Tempo { percent: 125 },
        Transport::TakeUp { id: 1 },
        Transport::Undo,
        Transport::Forget { id: 2 },
        Transport::Jump { key: 3 },
        Transport::Skip,
        Transport::Back,
    ]
}

fn changes() -> Vec<Change> {
    vec![
        Change::Shuffle,
        Change::Repeat(Repeat::All),
        Change::Repeat(Repeat::One),
        Change::Repeat(Repeat::Off),
        Change::Add {
            ids: ids(),
            spot: Spot::End,
        },
        Change::Move {
            key: 1,
            before: Some(2),
        },
        Change::Add {
            ids: ids(),
            spot: Spot::Next,
        },
        Change::Move {
            key: 1,
            before: None,
        },
        Change::Remove { key: 1 },
        Change::Clear,
    ]
}

/// Loads of songs placed by sound and of the listening log.
fn log_loads() -> Vec<(Load, &'static str)> {
    vec![
        (Load::BySound(BySound::Catalog { count: 3 }), "catalog"),
        (
            Load::BySound(BySound::CatalogWith {
                count: 3,
                id: "a".into(),
            }),
            "catalog",
        ),
        (Load::BySound(BySound::Sounds { ids: ids() }), "catalog"),
        (
            Load::Past(Past::History {
                years: vec![(1, 2)],
            }),
            "history",
        ),
        (
            Load::Past(Past::OnDay {
                spans: vec![(1, 2)],
                named: 3,
            }),
            "onDay",
        ),
        (
            Load::Past(Past::Diary {
                spans: vec![(1, 2)],
            }),
            "diary",
        ),
        (
            Load::Past(Past::Heard {
                from: -1,
                to: 2,
                named: 3,
            }),
            "heard",
        ),
    ]
}

/// Every load with the name of the kind its report carries.
pub(super) fn loads() -> Vec<(Load, &'static str)> {
    let id = text;
    let albums = shelves();
    let writes = writes()
        .into_iter()
        .map(|write| (Load::Write(write), "toPlaylist"));
    log_loads()
        .into_iter()
        .chain([
            (
                Load::Describe {
                    text: id(),
                    count: 2,
                },
                "describe",
            ),
            (
                Load::Find {
                    text: id(),
                    count: 2,
                },
                "find",
            ),
            (Load::Genres, "genres"),
            (Load::Local(Local::Outputs), "outputs"),
            (
                Load::Local(Local::FindHeadphones { text: id() }),
                "findHeadphones",
            ),
            (Load::Artist { id: id() }, "artist"),
            (Load::Lists(Lists::Playlists), "playlists"),
            (Load::Lists(Lists::Playlist { id: id() }), "playlist"),
            (Load::Lists(Lists::Rules { id: None }), "rules"),
            (Load::Lists(Lists::Smooth { id: id() }), "smooth"),
            (Load::Lists(Lists::Suggest { id: id() }), "suggestions"),
            (
                Load::Way {
                    from: WayEnd {
                        what: What::Song,
                        id: id(),
                    },
                    to: WayEnd {
                        what: What::Album,
                        id: id(),
                    },
                    count: 2,
                },
                "way",
            ),
            (Load::Lyrics { id: id() }, "lyrics"),
            (Load::WorkedOut(WorkedOut::Wave { id: id() }), "wave"),
            (
                Load::WorkedOut(WorkedOut::WaveFine { id: id() }),
                "waveFine",
            ),
            (Load::WorkedOut(WorkedOut::Grid { id: id() }), "grid"),
            (Load::AlbumNotes { id: id() }, "albumNotes"),
            (
                Load::Endless(Endless::Radio {
                    what: What::Album,
                    id: id(),
                }),
                "radio",
            ),
        ])
        .chain(endless_loads())
        .chain(albums.map(|(shelves, kind)| (Load::Albums(shelves), kind)))
        .chain(writes)
        .collect()
}

fn endless_loads() -> Vec<(Load, &'static str)> {
    let id = text;
    vec![
        (Load::Endless(Endless::Stations), "stations"),
        (Load::Endless(Endless::Tune { id: id() }), "tune"),
        (Load::Endless(Endless::Radios), "radios"),
        (Load::Endless(Endless::TuneLive { id: id() }), "tune"),
        (Load::Endless(Endless::Places), "places"),
        (Load::Endless(Endless::Place { id: id() }), "place"),
        (Load::Endless(Endless::TuneStation { id: id() }), "tune"),
        (Load::Endless(Endless::KeptStations), "kept"),
        (
            Load::Endless(Endless::FindPlaces { text: id() }),
            "findPlaces",
        ),
    ]
}

fn shelves() -> [(Shelves, &'static str); 7] {
    let id = text;
    let shelf = Shelves::Shelf {
        order: id(),
        count: 1,
    };
    let page = Shelves::Page {
        order: id(),
        count: 2,
        offset: 4,
    };
    [
        (shelf, "shelf"),
        (Shelves::One { id: id() }, "album"),
        (page, "albums"),
        (Shelves::Picks, "picks"),
        (Shelves::Unheard { count: 1 }, "unheard"),
        (Shelves::Lately { count: 1 }, "lately"),
        (Shelves::Later, "later"),
    ]
}

fn writes() -> Vec<Write> {
    let id = text;
    vec![
        Write::Add {
            id: id(),
            ids: ids(),
        },
        Write::New {
            name: id(),
            ids: ids(),
        },
        Write::Rename {
            id: id(),
            name: id(),
        },
        Write::Delete { id: id() },
        Write::SaveRules {
            id: Some(id()),
            name: id(),
            rules: id(),
        },
        Write::Remove {
            id: id(),
            index: 1,
            song: id(),
        },
        Write::Move {
            id: id(),
            from: 1,
            to: 2,
            song: id(),
        },
    ]
}

fn queries() -> Vec<Query> {
    let mut queries: Vec<Query> = loads()
        .into_iter()
        .map(|(load, _)| Query::Load(load))
        .collect();
    queries.extend([
        Query::Settings,
        Query::LaterIds,
        Query::Nearest {
            valence: 0.5,
            energy: 0.25,
            skip: ids(),
        },
        Query::NearestMany {
            valence: 0.5,
            energy: 0.25,
            bpm: 120.0,
            count: 3,
            skip: ids(),
        },
        Query::ByTempo {
            bpm: 90.0,
            skip: ids(),
        },
        Query::BridgePath {
            from: text(),
            to: text(),
            steps: 4,
        },
        Query::FillPlan {
            seconds: 600.0,
            arc: vec![0.1, 0.9],
        },
    ]);
    queries
}

fn value() -> Json {
    Json::new(r#"{"a":"x\ny"}"#.into())
}

fn updates() -> Vec<Update> {
    let mut updates = vec![
        Update::Levels(Levels {
            level: 0.5,
            low: 0.25,
            mid: 0.0,
            high: 1.0,
            beats: 3,
            spectrum: Json::new("[0.5]".into()),
        }),
        Update::Wave(Wave {
            rate: 48_000,
            samples: vec![i16::MIN, -1, 0, i16::MAX],
        }),
        Update::Trouble(text()),
        Update::Haptik(value()),
        Update::Cover {
            id: text(),
            size: 64,
            url: "file:///a".into(),
        },
        Update::Ready {
            ready: true,
            muse: false,
        },
        Update::Raise {
            show: Show::Window,
            token: Some(text()),
        },
        Update::Raise {
            token: None,
            show: Show::Mini {
                at: Some((1900, 1070)),
            },
        },
        Update::Quit,
    ];
    updates.extend(properties().into_iter().map(|property| Update::Set {
        property,
        value: value(),
    }));
    updates.extend(reports());
    updates
}

/// One report of every kind, and every way a load ends.
fn reports() -> Vec<Update> {
    let outcomes = [Outcome::Empty, Outcome::Failed(text()), Outcome::Replaced];
    let kinds = Kind::ALL.iter().map(|kind| (*kind, Outcome::Ok));
    let ends = outcomes.map(|outcome| (Kind::ToPlaylist, outcome));
    kinds
        .chain(ends)
        .map(|(kind, outcome)| Update::Loaded {
            id: 4,
            kind,
            outcome,
        })
        .collect()
}

fn properties() -> Vec<Property> {
    let live = [
        Live::Status,
        Live::Queue,
        Live::Begun,
        Live::Marks,
        Live::Connection,
        Live::Settings,
        Live::Presets,
    ];
    let found = [
        Found::Catalog,
        Found::Shelf,
        Found::History,
        Found::Described,
        Found::Found,
        Found::Albums,
        Found::Genres,
        Found::Artist,
        Found::Way,
    ];
    let pages = [
        Page::Playlists,
        Page::Playlist,
        Page::Rules,
        Page::Picks,
        Page::Lately,
        Page::Later,
        Page::LaterIds,
        Page::Unheard,
        Page::Heard,
        Page::OnDay,
        Page::Diary,
        Page::Lyrics,
        Page::Wave,
        Page::WaveFine,
        Page::Grid,
        Page::AlbumNotes,
        Page::Stations,
        Page::Radios,
        Page::Outputs,
        Page::Places,
        Page::Place,
        Page::PlaceHits,
        Page::Headphones,
        Page::Kept,
        Page::Suggestions,
    ];
    let live = live.into_iter().map(Property::Player);
    let found = found.into_iter().map(Property::Library);
    live.chain(found)
        .chain(pages.into_iter().map(Property::Page))
        .collect()
}
