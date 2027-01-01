use std::collections::HashSet;
use std::io::Cursor;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::*;

fn round<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(messages: &[T]) {
    let mut wire = Vec::new();
    for message in messages {
        send(&mut wire, message).unwrap();
    }
    assert_eq!(
        wire.iter().filter(|byte| **byte == b'\n').count(),
        messages.len()
    );

    let mut lines = Lines::new(Cursor::new(wire));
    for message in messages {
        assert_eq!(lines.read::<T>().unwrap().as_ref(), Some(message));
    }
    assert_eq!(lines.read::<T>(), Ok(None));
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
        Command::Transport(Transport::CentreHead),
        Command::Transport(Transport::Head {
            wish: HeadWish::Calibrate,
        }),
        Command::HeadFeed(Feed::On),
        Command::Queue(Change::Clear),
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
            parts: vec![json!({"id": "a", "gain": 0.5})],
            fade: 2.0,
        },
        Play::ToQueue { fade: 1.0 },
        Play::LeaveLive,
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
        Change::Add {
            ids: ids(),
            spot: Spot::Next,
        },
        Change::Move {
            key: 1,
            before: None,
        },
        Change::Remove { key: 1 },
    ]
}

fn loads() -> Vec<Load> {
    let id = text;
    let albums = shelves().into_iter().map(Load::Albums);
    let writes = writes().into_iter().map(Load::Write);
    [
        Load::BySound(BySound::Catalog { count: 3 }),
        Load::BySound(BySound::CatalogWith {
            count: 3,
            id: "a".into(),
        }),
        Load::BySound(BySound::Sounds { ids: ids() }),
        Load::Past(Past::History { years: Vec::new() }),
        Load::Past(Past::OnDay {
            spans: vec![(1, 2)],
            named: 3,
        }),
        Load::Past(Past::Diary {
            spans: vec![(1, 2)],
        }),
        Load::Past(Past::Heard {
            from: -1,
            to: 2,
            named: 3,
        }),
        Load::Describe {
            text: id(),
            count: 2,
        },
        Load::Find {
            text: id(),
            count: 2,
        },
        Load::Genres,
        Load::Local(Local::Outputs),
        Load::Local(Local::FindHeadphones { text: id() }),
        Load::Artist { id: id() },
        Load::Lists(Lists::Playlists),
        Load::Lists(Lists::Playlist { id: id() }),
        Load::Lists(Lists::Rules { id: None }),
        Load::Lists(Lists::Smooth { id: id() }),
        Load::Lists(Lists::Suggest { id: id() }),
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
        Load::Lyrics { id: id() },
        Load::WorkedOut(WorkedOut::Wave { id: id() }),
        Load::WorkedOut(WorkedOut::WaveFine { id: id() }),
        Load::WorkedOut(WorkedOut::Grid { id: id() }),
        Load::AlbumNotes { id: id() },
        Load::Endless(Endless::Radio {
            what: What::Album,
            id: id(),
        }),
        Load::Endless(Endless::Stations),
        Load::Endless(Endless::Tune { id: id() }),
        Load::Endless(Endless::Radios),
        Load::Endless(Endless::TuneLive { id: id() }),
        Load::Endless(Endless::Places),
        Load::Endless(Endless::Place { id: id() }),
        Load::Endless(Endless::TuneStation { id: id() }),
        Load::Endless(Endless::KeptStations),
        Load::Endless(Endless::FindPlaces { text: id() }),
    ]
    .into_iter()
    .chain(albums)
    .chain(writes)
    .collect()
}

fn shelves() -> Vec<Shelves> {
    let id = text;
    vec![
        Shelves::Shelf {
            order: id(),
            count: 1,
        },
        Shelves::One { id: id() },
        Shelves::Page {
            order: id(),
            count: 2,
            offset: 4,
        },
        Shelves::Picks,
        Shelves::Unheard { count: 1 },
        Shelves::Lately { count: 1 },
        Shelves::Later,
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
    let mut queries: Vec<Query> = loads().into_iter().map(Query::Load).collect();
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

#[test]
fn every_request_comes_through() {
    let mut messages: Vec<ToService> = commands().into_iter().map(ToService::Do).collect();
    let asks = queries().into_iter().zip(1..);
    messages.extend(asks.map(|(query, id)| ToService::Ask { id, query }));
    messages.push(ToService::Raised);
    round(&messages);
}

/// Every load as it goes over the socket, and the kind its report carries. The text is
/// pinned: the groups of the enum do not show on the wire.
#[test]
fn every_load_keeps_its_line_and_kind() {
    const TABLE: [(&str, &str); 43] = [
        (r#"{"Catalog":{"count":1}}"#, "catalog"),
        (r#"{"CatalogWith":{"count":1,"id":"a"}}"#, "catalog"),
        (r#"{"Sounds":{"ids":["a"]}}"#, "catalog"),
        (r#"{"History":{"years":[[1,2]]}}"#, "history"),
        (r#"{"OnDay":{"spans":[[1,2]],"named":3}}"#, "onDay"),
        (r#"{"Diary":{"spans":[[1,2]]}}"#, "diary"),
        (r#"{"Heard":{"from":1,"to":2,"named":3}}"#, "heard"),
        (r#"{"Describe":{"text":"a","count":1}}"#, "describe"),
        (r#"{"Find":{"text":"a","count":1}}"#, "find"),
        (r#""Genres""#, "genres"),
        (r#"{"Artist":{"id":"a"}}"#, "artist"),
        (r#""Playlists""#, "playlists"),
        (r#"{"Playlist":{"id":"a"}}"#, "playlist"),
        (r#"{"Rules":{"id":null}}"#, "rules"),
        (
            r#"{"Way":{"from":{"what":"Song","id":"a"},"to":{"what":"Album","id":"a"},"count":1}}"#,
            "way",
        ),
        (r#"{"Lyrics":{"id":"a"}}"#, "lyrics"),
        (r#"{"Wave":{"id":"a"}}"#, "wave"),
        (r#"{"WaveFine":{"id":"a"}}"#, "waveFine"),
        (r#"{"Grid":{"id":"a"}}"#, "grid"),
        (r#"{"AlbumNotes":{"id":"a"}}"#, "albumNotes"),
        (r#"{"Radio":{"what":"Album","id":"a"}}"#, "radio"),
        (r#""Stations""#, "stations"),
        (r#"{"Tune":{"id":"a"}}"#, "tune"),
        (r#""Radios""#, "radios"),
        (r#"{"TuneLive":{"id":"a"}}"#, "tune"),
        (r#""Places""#, "places"),
        (r#"{"Place":{"id":"a"}}"#, "place"),
        (r#"{"FindPlaces":{"text":"a"}}"#, "findPlaces"),
        (r#"{"TuneStation":{"id":"a"}}"#, "tune"),
        (r#""KeptStations""#, "kept"),
        (r#"{"Smooth":{"id":"a"}}"#, "smooth"),
        (r#"{"Suggest":{"id":"a"}}"#, "suggestions"),
        (r#""Outputs""#, "outputs"),
        (r#"{"Albums":{"Shelf":{"order":"a","count":1}}}"#, "shelf"),
        (r#"{"Albums":{"One":{"id":"a"}}}"#, "album"),
        (
            r#"{"Albums":{"Page":{"order":"a","count":1,"offset":0}}}"#,
            "albums",
        ),
        (r#"{"Albums":"Picks"}"#, "picks"),
        (r#"{"Albums":{"Unheard":{"count":1}}}"#, "unheard"),
        (r#"{"Albums":{"Lately":{"count":1}}}"#, "lately"),
        (r#"{"Albums":"Later"}"#, "later"),
        (r#"{"FindHeadphones":{"text":"a"}}"#, "findHeadphones"),
        (r#"{"Write":{"Delete":{"id":"a"}}}"#, "toPlaylist"),
        (r#"{"Write":{"New":{"name":"a","ids":[]}}}"#, "toPlaylist"),
    ];

    for (line, kind) in TABLE {
        let load: Load = serde_json::from_str(line).expect(line);
        assert_eq!(serde_json::to_string(&load).unwrap(), line);
        assert_eq!(load.kind().name(), kind, "{line}");
    }

    let rows: HashSet<&str> = TABLE.iter().map(|(_, kind)| *kind).collect();
    let missing: Vec<&str> = Kind::ALL
        .iter()
        .map(|kind| kind.name())
        .filter(|name| !rows.contains(name))
        .collect();
    assert!(missing.is_empty(), "no line in TABLE for {missing:?}");

    let loaded: HashSet<Kind> = loads().iter().map(Load::kind).collect();
    let missing: Vec<&Kind> = Kind::ALL
        .iter()
        .filter(|kind| !loaded.contains(kind))
        .collect();
    assert!(missing.is_empty(), "none in loads() for {missing:?}");
}

/// QML tells loads apart by name: every kind needs one of its own.
#[test]
fn every_kind_has_a_name_of_its_own() {
    let names: HashSet<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
    assert!(!names.contains(""), "a kind without a name");
    assert_eq!(names.len(), Kind::ALL.len(), "two kinds share a name");
}

#[test]
fn every_reply_and_update_comes_through() {
    let value = Json::new(r#"{"a":"x\ny"}"#.into());
    let replies = [
        Reply::Id(7),
        Reply::Text(text()),
        Reply::Json(value.clone()),
    ];
    let mut messages: Vec<ToWindow> = replies
        .into_iter()
        .map(|reply| ToWindow::Reply { id: 1, reply })
        .collect();
    let updates = [
        Update::Set {
            property: Property::Library(Found::Catalog),
            value: value.clone(),
        },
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
        Update::Haptik(value),
        Update::Loaded {
            id: 4,
            kind: Kind::ToPlaylist,
            outcome: Outcome::Failed(text()),
        },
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
    messages.extend(updates.into_iter().map(ToWindow::Update));
    messages.extend([ToWindow::Welcome { protocol: 1 }, ToWindow::Taken]);
    round(&messages);
}

#[test]
fn finished_json_rides_along_unescaped() {
    let mut wire = Vec::new();
    let value = Json::new("{\"a\":\n1}".into());
    send(&mut wire, &Reply::Json(value)).unwrap();
    assert_eq!(wire, b"{\"Json\":{\"a\": 1}}\n");
}

#[test]
fn text_that_is_no_json_becomes_null() {
    assert_eq!(Json::new("{".into()).text(), "null");
}

#[test]
fn no_number_stays_no_number() {
    let mut wire = Vec::new();
    send(&mut wire, &Transport::Seek { seconds: f64::NAN }).unwrap();
    let read = Lines::new(Cursor::new(wire)).read::<Transport>().unwrap();
    assert!(matches!(read, Some(Transport::Seek { seconds }) if seconds.is_nan()));
}

#[test]
fn a_broken_line_is_reported_without_what_it_said() {
    let line = "{\"Do\":{\"SetSetting\":{\"key\":\"navidrome.password\",\"value\":\"hunter2\"}}\n";
    let why = Lines::new(Cursor::new(line))
        .read::<ToService>()
        .unwrap_err();
    assert!(matches!(why, FrameError::Broken { .. }));
    assert!(!format!("{why} {why:?}").contains("hunter2"));

    let wrong = "{\"Do\":\"hunter2\"}\n";
    let why = Lines::new(Cursor::new(wrong))
        .read::<ToService>()
        .unwrap_err();
    assert!(!format!("{why} {why:?}").contains("hunter2"));
}

#[test]
fn half_a_line_is_cut_off() {
    let mut lines = Lines::new(Cursor::new(
        "{\"Do\":{\"Transport\":\"Pause\"}}\n{\"Do\":\"Pau",
    ));
    let first = lines.read::<ToService>();
    assert_eq!(
        first,
        Ok(Some(ToService::Do(Command::Transport(Transport::Pause))))
    );
    assert_eq!(lines.read::<ToService>(), Err(FrameError::Cut));
}

/// QML's words for the choices and what each means; a word nobody knows falls to the last
/// arm of its `parse`, and case counts.
#[test]
fn each_word_means_one_choice() {
    fn read<T: PartialEq + std::fmt::Debug>(parse: fn(&str) -> T, table: &[(&str, T)]) {
        for (word, meant) in table {
            assert_eq!(parse(word), *meant, "{word:?}");
        }
    }

    read(
        SleepKind::parse,
        &[
            ("after", SleepKind::After),
            ("song", SleepKind::Song),
            ("off", SleepKind::Off),
            ("", SleepKind::Off),
            ("Song", SleepKind::Off),
        ],
    );
    read(
        Repeat::parse,
        &[
            ("one", Repeat::One),
            ("all", Repeat::All),
            ("off", Repeat::Off),
            ("", Repeat::Off),
            ("All", Repeat::Off),
        ],
    );
    read(
        Spot::parse,
        &[
            ("next", Spot::Next),
            ("end", Spot::End),
            ("", Spot::End),
            ("Next", Spot::End),
        ],
    );
    // A mark takes an unknown word for a song; a radio has none to start from a song.
    read(
        What::parse,
        &[
            ("song", What::Song),
            ("album", What::Album),
            ("artist", What::Artist),
            ("", What::Song),
            ("Album", What::Song),
        ],
    );
}

#[test]
fn a_token_that_is_too_long_or_holds_a_nul_is_dropped() {
    let longest = "t".repeat(TOKEN_MAX);
    assert_eq!(usable_token(Some(longest.clone())), Some(longest.clone()));
    assert_eq!(usable_token(Some(longest + "t")), None);
    assert_eq!(usable_token(Some("a\0b".into())), None);
    assert_eq!(usable_token(Some(String::new())), None);
    assert_eq!(usable_token(None), None);
}

/// QML gets the click of a `Show` as `--at` takes it.
#[test]
fn a_shows_click_is_a_word_for_qml() {
    let at = Some((-5, 30));
    assert_eq!(Show::Mini { at }.at(), "-5,30");
    assert_eq!(Show::Mini { at: None }.at(), "");
    assert_eq!(Show::Window.at(), "");
}

/// What two versions of klang say first: these spellings are for good.
#[test]
fn the_greeting_of_versions_is_spelled_for_good() {
    let mut wire = Vec::new();
    send(&mut wire, &ToWindow::Welcome { protocol: 1 }).unwrap();
    send(&mut wire, &ToService::MakeWay).unwrap();
    send(&mut wire, &ToWindow::Taken).unwrap();
    assert_eq!(
        wire,
        b"{\"Welcome\":{\"protocol\":1}}\n\"MakeWay\"\n\"Taken\"\n"
    );

    // A later one says more.
    let later = b"{\"Welcome\":{\"protocol\":7,\"build\":\"x\"}}\n";
    let read = Lines::new(Cursor::new(later)).read::<ToWindow>().unwrap();
    assert_eq!(read, Some(ToWindow::Welcome { protocol: 7 }));
}
