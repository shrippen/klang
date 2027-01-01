//! Every kind of load the whole way: its line on the socket in, what it loads out.

use std::collections::BTreeSet;
use std::io::Write;

use klang_wire::{Kind, Outcome, Page, Update};
use serde_json::{Value, json};

use super::*;

/// What one load led to.
struct Came {
    kind: &'static str,
    /// What was set while it ran: the property as `{:?}` writes it, and its JSON.
    told: Vec<(String, Value)>,
}

struct Window {
    stream: UnixStream,
    lines: Lines<UnixStream>,
    asked: u32,
    /// The names of the kinds reported so far.
    seen: BTreeSet<&'static str>,
}

impl Window {
    /// The line of `load`, then everything up to its report, which must not be a failure.
    fn load(&mut self, load: &Value) -> Came {
        self.asked += 1;
        let line = json!({"Ask": {"id": self.asked, "query": {"Load": load}}});
        writeln!(self.stream, "{line}").unwrap();

        let (mut id, mut told, mut reports) = (None, Vec::new(), Vec::new());
        loop {
            match self.next() {
                ToWindow::Reply {
                    reply: Reply::Id(given),
                    ..
                } => id = Some(given),
                ToWindow::Update(Update::Set { property, value }) => {
                    let value = serde_json::from_str(value.text()).unwrap();
                    told.push((format!("{property:?}"), value));
                }
                ToWindow::Update(Update::Loaded {
                    id, kind, outcome, ..
                }) => reports.push((id, kind, outcome)),
                _ => {}
            }
            let Some((_, kind, outcome)) = reports.iter().find(|(of, ..)| Some(*of) == id) else {
                continue;
            };
            assert!(
                matches!(outcome, Outcome::Ok | Outcome::Empty),
                "{load}: {outcome:?}"
            );
            self.seen.insert(kind.name());
            return Came {
                kind: kind.name(),
                told,
            };
        }
    }

    fn next(&mut self) -> ToWindow {
        let message = self.lines.read::<ToWindow>().unwrap();
        message.expect("the stream ended")
    }

    /// What `load` set `property` to.
    fn brought(&mut self, load: Value, property: &str) -> Value {
        let came = self.load(&load);
        let found = came
            .told
            .into_iter()
            .rev()
            .find(|(name, _)| name == property);
        found
            .unwrap_or_else(|| panic!("{load} set no {property}"))
            .1
    }
}

fn text(value: &Value) -> String {
    value.as_str().expect("a text").to_string()
}

fn ids(list: &Value) -> Vec<String> {
    let rows = list.as_array().expect("a list");
    rows.iter().map(|row| text(&row["id"])).collect()
}

fn page(page: Page) -> String {
    format!("{:?}", Property::Page(page))
}

fn found(found: klang_wire::Found) -> String {
    format!("{:?}", Property::Library(found))
}

/// What the rows of the tables are about.
struct World {
    album: String,
    artist: String,
    /// Two songs, neither among the first two of the catalog.
    songs: [String; 2],
}

type Check = Box<dyn Fn(&Value) -> bool>;
/// A load, its kind, and what it sets with what must hold of it.
type Row = (Value, &'static str, Option<(String, Check)>);

fn sets(property: String, check: impl Fn(&Value) -> bool + 'static) -> Option<(String, Check)> {
    Some((property, Box::new(check)))
}

fn len(rows: usize) -> impl Fn(&Value) -> bool {
    move |value| value.as_array().is_some_and(|list| list.len() == rows)
}

fn of(id: &str) -> impl Fn(&Value) -> bool + use<> {
    let id = id.to_string();
    move |value| value["id"] == id.as_str()
}

fn check_rows(window: &mut Window, rows: Vec<Row>) {
    for (load, kind, set) in rows {
        let came = window.load(&load);
        assert_eq!(came.kind, kind, "{load}");
        let Some((property, holds)) = set else {
            continue;
        };
        let value = came.told.iter().rev().find(|(name, _)| *name == property);
        let value = value.unwrap_or_else(|| panic!("{load} set no {property}"));
        assert!(holds(&value.1), "{load}: {}", value.1);
    }
}

fn song_rows(world: &World) -> Vec<Row> {
    use klang_wire::Found;
    let [song, other] = world.songs.clone();
    let has = |id: String| move |value: &Value| ids(value).contains(&id);
    let only = other.clone();

    vec![
        (
            json!({"Catalog": {"count": 2}}),
            "catalog",
            sets(found(Found::Catalog), len(2)),
        ),
        (
            json!({"CatalogWith": {"count": 2, "id": song}}),
            "catalog",
            sets(found(Found::Catalog), has(song.clone())),
        ),
        (
            json!({"Sounds": {"ids": [other]}}),
            "catalog",
            sets(found(Found::Catalog), move |value| {
                ids(value) == [only.clone()]
            }),
        ),
        (
            json!({"History": {"years": []}}),
            "history",
            sets(found(Found::History), |value| value["rows"].is_array()),
        ),
        (
            json!({"Heard": {"from": 0, "to": 4_000_000_000_i64, "named": 2}}),
            "heard",
            // Begin and end the other way round would find nothing.
            sets(page(Page::Heard), |value| {
                value["songCount"].as_u64() > Some(0)
            }),
        ),
        (
            json!({"Describe": {"text": "calm", "count": 2}}),
            "describe",
            sets(found(Found::Described), Value::is_array),
        ),
        (
            json!({"Find": {"text": "nebelhorn", "count": 5}}),
            "find",
            sets(found(Found::Found), |value| value["songs"].is_array()),
        ),
        (
            json!({"Way": {
                "from": {"what": "Song", "id": song},
                "to": {"what": "Song", "id": other},
                "count": 5,
            }}),
            "way",
            sets(found(Found::Way), {
                let ends = [song.clone(), other.clone()];
                move |value| {
                    let ids = ids(&value["songs"]);
                    ids.len() == 5 && [ids[0].clone(), ids[4].clone()] == ends
                }
            }),
        ),
    ]
}

/// What is shown of the song itself: its words and its drawings.
fn drawn_rows(world: &World) -> Vec<Row> {
    let song = world.songs[0].clone();

    vec![
        (
            json!({"Lyrics": {"id": song}}),
            "lyrics",
            sets(page(Page::Lyrics), of(&song)),
        ),
        (
            json!({"Wave": {"id": song}}),
            "wave",
            sets(page(Page::Wave), of(&song)),
        ),
        (
            json!({"WaveFine": {"id": song}}),
            "waveFine",
            sets(page(Page::WaveFine), of(&song)),
        ),
        (
            json!({"Grid": {"id": song}}),
            "grid",
            sets(page(Page::Grid), of(&song)),
        ),
    ]
}

fn album_rows(world: &World) -> Vec<Row> {
    use klang_wire::Found;
    let (album, artist) = (world.album.as_str(), world.artist.as_str());
    let one = album.to_string();

    vec![
        (
            json!({"Albums": {"Shelf": {"order": "name", "count": 3}}}),
            "shelf",
            sets(found(Found::Shelf), len(3)),
        ),
        (
            json!({"Albums": {"One": {"id": album}}}),
            "album",
            sets(found(Found::Shelf), move |value| {
                ids(value) == [one.clone()]
            }),
        ),
        (
            json!({"Albums": {"Page": {"order": "name", "count": 4, "offset": 1}}}),
            "albums",
            sets(found(Found::Albums), len(4)),
        ),
        (
            json!({"Albums": "Picks"}),
            "picks",
            sets(page(Page::Picks), Value::is_array),
        ),
        (
            json!({"Albums": {"Unheard": {"count": 2}}}),
            "unheard",
            sets(page(Page::Unheard), Value::is_array),
        ),
        (
            json!({"Albums": {"Lately": {"count": 2}}}),
            "lately",
            sets(page(Page::Lately), |value| value["added"].is_array()),
        ),
        (
            json!({"Albums": "Later"}),
            "later",
            sets(page(Page::Later), {
                let album = album.to_string();
                move |value| ids(value) == [album.clone()]
            }),
        ),
        (
            json!({"AlbumNotes": {"id": album}}),
            "albumNotes",
            sets(page(Page::AlbumNotes), of(album)),
        ),
        (
            json!({"Artist": {"id": artist}}),
            "artist",
            sets(found(Found::Artist), of(artist)),
        ),
    ]
}

fn list_rows(world: &World) -> Vec<Row> {
    use klang_wire::Found;
    let album = world.album.as_str();

    vec![
        (
            json!({"Diary": {"spans": [[0, 4_000_000_000_i64]]}}),
            "diary",
            sets(page(Page::Diary), |value| {
                value["days"][0]["runs"].is_array() && value["missing"].is_null()
            }),
        ),
        (
            json!("Genres"),
            "genres",
            sets(found(Found::Genres), Value::is_array),
        ),
        (
            json!("Outputs"),
            "outputs",
            sets(page(Page::Outputs), Value::is_array),
        ),
        (
            json!({"FindHeadphones": {"text": "hd"}}),
            "findHeadphones",
            sets(page(Page::Headphones), Value::is_object),
        ),
        (
            json!("Playlists"),
            "playlists",
            sets(page(Page::Playlists), Value::is_array),
        ),
        (
            json!({"Playlist": {"id": "most-played"}}),
            "playlist",
            sets(page(Page::Playlist), of("most-played")),
        ),
        (
            json!({"Rules": {"id": null}}),
            "rules",
            sets(page(Page::Rules), of("")),
        ),
        (
            json!({"Rules": {"id": "most-played"}}),
            "rules",
            sets(page(Page::Rules), of("most-played")),
        ),
        (
            json!({"OnDay": {"spans": [[0, 4_000_000_000_i64]], "named": 2}}),
            "onDay",
            sets(page(Page::OnDay), |value| value["days"].is_array()),
        ),
        (json!({"Smooth": {"id": "late-night"}}), "smooth", None),
        (
            json!({"Suggest": {"id": "late-night"}}),
            "suggestions",
            sets(page(Page::Suggestions), of("late-night")),
        ),
        (
            json!({"Radio": {"what": "Album", "id": album}}),
            "radio",
            None,
        ),
    ]
}

/// The playlist called `name`, as the list has it now.
fn listed(window: &mut Window, name: &str) -> Option<Value> {
    let lists = window.brought(json!("Playlists"), &page(Page::Playlists));
    let lists = lists.as_array().expect("a list").clone();
    lists.into_iter().find(|list| list["name"] == name)
}

fn songs_of(window: &mut Window, id: &str) -> Vec<String> {
    let load = json!({"Playlist": {"id": id}});
    ids(&window.brought(load, &page(Page::Playlist))["songs"])
}

fn write(window: &mut Window, write: Value) {
    let came = window.load(&json!({"Write": write}));
    assert_eq!(came.kind, "toPlaylist", "{write}");
}

/// Each write changes the playlist in its own way.
fn check_writes(window: &mut Window, [song, other]: &[String; 2]) {
    write(window, json!({"New": {"name": "made", "ids": [song]}}));
    let id = text(&listed(window, "made").expect("new")["id"]);
    write(window, json!({"Add": {"id": id, "ids": [other]}}));
    assert_eq!(songs_of(window, &id), [song.clone(), other.clone()]);

    write(
        window,
        json!({"Move": {"id": id, "from": 0, "to": 1, "song": song}}),
    );
    assert_eq!(songs_of(window, &id), [other.clone(), song.clone()]);
    write(
        window,
        json!({"Remove": {"id": id, "index": 0, "song": other}}),
    );
    assert_eq!(songs_of(window, &id), std::slice::from_ref(song));

    write(window, json!({"Rename": {"id": id, "name": "renamed"}}));
    assert!(listed(window, "renamed").is_some());
    write(window, json!({"Delete": {"id": id}}));
    assert!(listed(window, "renamed").is_none());

    let rules = r#"{"conditions":[{"field":"year","op":"atLeast","value":1}],"limit":3}"#;
    let smart = json!({"SaveRules": {"id": null, "name": "smart", "rules": rules}});
    write(window, smart);
    assert_eq!(listed(window, "smart").expect("rules saved")["count"], 3);
}

/// The list of the world's radios, which takes a yes first.
fn check_places(window: &mut Window) {
    let yes = Command::SetSetting {
        key: "radio-browser".into(),
        value: "true".into(),
    };
    send(&mut window.stream, &ToService::Do(yes)).unwrap();

    let places = window.brought(json!("Places"), &page(Page::Places));
    let id = text(&places[0]["id"]);
    let place = window.brought(json!({"Place": {"id": id}}), &page(Page::Place));
    assert_eq!(place["id"], id.as_str());

    let found = json!({"FindPlaces": {"text": "tram"}});
    let hits = window.brought(found, &page(Page::PlaceHits));
    assert_eq!(hits["text"], "tram");

    let came = window.load(&json!("KeptStations"));
    assert_eq!(came.kind, "kept");
    let came = window.load(&json!({"TuneStation": {"id": "tram-nine"}}));
    assert_eq!(came.kind, "tune");
}

/// Stations only play, so they come last.
fn check_stations(window: &mut Window) {
    let stations = window.brought(json!("Stations"), &page(Page::Stations));
    let first = text(&stations[0]["id"]);
    let came = window.load(&json!({"Tune": {"id": first}}));
    assert_eq!(came.kind, "tune");

    let radios = window.brought(json!("Radios"), &page(Page::Radios));
    assert_eq!(radios[0]["id"], "harbour-wave");
    let came = window.load(&json!({"TuneLive": {"id": "harbour-wave"}}));
    assert_eq!(came.kind, "tune");
}

fn world(window: &mut Window) -> World {
    use klang_wire::Found;
    let catalog = found(Found::Catalog);
    let few = ids(&window.brought(json!({"Catalog": {"count": 2}}), &catalog));
    let all = window.brought(json!({"Catalog": {"count": 40}}), &catalog);
    let mut rest = ids(&all).into_iter().filter(|id| !few.contains(id));
    let songs = [
        rest.next().expect("a song"),
        rest.next().expect("two songs"),
    ];

    let order = json!({"Albums": {"Shelf": {"order": "name", "count": 1}}});
    let shelf = window.brought(order, &found(Found::Shelf));
    World {
        album: text(&shelf[0]["id"]),
        artist: text(&shelf[0]["artistId"]),
        songs,
    }
}

#[test]
fn every_load_brings_what_its_line_asks_for() {
    let dir = tempfile::tempdir().unwrap();
    let (mut stream, theirs) = UnixStream::pair().unwrap();
    let scratch = dir.path().to_path_buf();
    // With the person's yes to OPRA, whose list the demo has made up.
    let core = move || {
        let mut core = Core::scratch(&scratch, Scratch::Demo);
        core.set_setting("opra", "true").unwrap();
        core
    };
    let service = serve(core, |_| {}).unwrap();
    service.attach(theirs).unwrap();
    let service = service.close();
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    let lines = Lines::new(stream.try_clone().unwrap());
    send(&mut stream, &ToService::Do(Command::Start)).unwrap();
    let mut window = Window {
        stream,
        lines,
        asked: 0,
        seen: BTreeSet::new(),
    };
    while !matches!(window.next(), ToWindow::Update(Update::Ready { .. })) {}

    let world = world(&mut window);
    let note = Command::NoteLater {
        id: world.album.clone(),
    };
    send(&mut window.stream, &ToService::Do(note)).unwrap();
    check_rows(&mut window, song_rows(&world));
    check_rows(&mut window, drawn_rows(&world));
    check_rows(&mut window, album_rows(&world));
    check_rows(&mut window, list_rows(&world));
    check_writes(&mut window, &world.songs);
    check_stations(&mut window);
    check_places(&mut window);

    let missing: Vec<&str> = Kind::ALL
        .iter()
        .map(|kind| kind.name())
        .filter(|name| !window.seen.contains(name))
        .collect();
    assert!(missing.is_empty(), "no load here reported {missing:?}");

    drop(window);
    let _ = service.join();
}
