//! Every kind of load: what it tells, how it ends, the songs it keeps, the hearts it takes.

use std::collections::BTreeSet;

use klang_player::history::{Found, Heard, Missing, YearShare};
use klang_player::{
    Album, Artist, ArtistInfo, Genre, Headphone, HeardHour, HeardSong, Hits, InternetRadio,
    KeyStore, Line, Listed, LookBack, Lyrics, OutputDevice, Playlist, RadioDirectory, RadioFound,
    RadioKind, RadioPlace, RadioStation, RadioWire, Reason, RulesPage, Song, Sound, Station,
};
use klang_wire::{Live, Property};
use serde_json::{Value, json};

use super::super::way::Way;
use super::super::{Arrived, Core, Kind, Outcome, Update};
use super::{Brought, Loaded};
use crate::lang::Lang;
use crate::views::{self, ArtistPage};

mod diary;
use diary::diary_case;

const WHY: &str = "no such luck";
const SONGS: [&str; 2] = ["s1", "s2"];
/// Every id the cases name; each is kept without a heart before a load.
const IDS: [&str; 6] = ["al1", "al2", "ar1", "ar2", "s1", "s2"];

fn song(id: &str) -> Song {
    Song {
        id: id.into(),
        title: format!("title of {id}"),
        starred: true,
        ..Song::default()
    }
}

fn album(id: &str) -> Album {
    Album {
        id: id.into(),
        starred: true,
        ..Album::default()
    }
}

fn artist(id: &str) -> Artist {
    Artist {
        id: id.into(),
        starred: true,
        ..Artist::default()
    }
}

/// One load that brings something, one that brings nothing.
struct Case {
    kind: Kind,
    full: Loaded,
    empty: Loaded,
    /// What `full` and `empty` tell; none: only the report.
    told: Option<(String, String)>,
    /// Ids of the songs `full` leaves to be played.
    songs: &'static [&'static str],
    /// Ids `full` brings a heart for.
    hearts: &'static [&'static str],
}

/// An update as its name and JSON.
fn shown(update: &Update) -> String {
    match update {
        Update::Set { property, value } => {
            let name = match property {
                Property::Player(one) => format!("{one:?}"),
                Property::Library(one) => format!("{one:?}"),
                Property::Page(one) => format!("{one:?}"),
            };
            format!("{} {}", name.to_lowercase(), value.text())
        }
        Update::Trouble(why) => format!("trouble {why}"),
        Update::Loaded { outcome, .. } => format!("loaded {outcome:?}"),
        _ => panic!("no update of a load"),
    }
}

fn told(name: &str, full: Value, empty: Value) -> Option<(String, String)> {
    Some((format!("{name} {full}"), format!("{name} {empty}")))
}

fn case(kind: Kind, full: Loaded, empty: Loaded, told: Option<(String, String)>) -> Case {
    Case {
        kind,
        full,
        empty,
        told,
        songs: &[],
        hearts: &[],
    }
}

fn sounds() -> Vec<Sound> {
    let sound = |id| Sound {
        song: song(id),
        energy: 0.5,
        valence: 0.5,
        bpm: 90.0,
    };
    SONGS.map(sound).to_vec()
}

fn catalog_case() -> Case {
    let json = Value::from(sounds().iter().map(views::sound).collect::<Vec<_>>());
    let full = Ok(Brought::catalog(sounds()));
    let empty = Ok(Brought::catalog(Vec::new()));
    let told = told("catalog", json, Value::Array(Vec::new()));
    Case {
        songs: &SONGS,
        ..case(Kind::Catalog, full, empty, told)
    }
}

fn shelf_case(kind: Kind) -> Case {
    let shelf = vec![(album("al1"), vec![song("s1")])];
    let json = Value::from(vec![views::album(&shelf[0].0, &shelf[0].1)]);
    let full = Ok(Brought::shelf(shelf));
    let empty = Ok(Brought::shelf(Vec::new()));
    let told = told("shelf", json, Value::Array(Vec::new()));
    Case {
        songs: &["s1"],
        hearts: &["al1", "s1"],
        ..case(kind, full, empty, told)
    }
}

fn history_case() -> Case {
    let row = |album| Heard {
        share: YearShare {
            year: 2025,
            album_id: "al1".into(),
            hours: 1.0,
        },
        album,
    };
    let found = Found {
        album: album("al1"),
        best: vec![song("s1")],
        tracks: vec![song("s1"), song("s2")],
    };
    let rows = vec![row(Ok(found)), row(Err(Missing::Gone))];
    let json = views::history(&rows);
    let full = Ok(Brought::history(rows));
    let empty = Ok(Brought::history(Vec::new()));
    let told = told("history", json, views::history(&[]));
    Case {
        songs: &SONGS,
        ..case(Kind::History, full, empty, told)
    }
}

fn heard_case() -> Case {
    let back = LookBack {
        songs: vec![HeardSong {
            song: song("s1"),
            plays: 2,
            seconds: 60.0,
        }],
        hours: vec![HeardHour {
            at: 3600,
            seconds: 60.0,
        }],
        song_count: 1,
        ..LookBack::default()
    };
    let json = views::look_back(&back);
    let empty = views::look_back(&LookBack::default());
    let full = Ok(Brought::heard(back));
    let told = told("heard", json, empty);
    Case {
        songs: &["s1"],
        hearts: &["s1"],
        ..case(
            Kind::Heard,
            full,
            Ok(Brought::heard(LookBack::default())),
            told,
        )
    }
}

/// The page says how many plays are missing.
#[test]
fn the_missing_plays_reach_the_page() {
    let back = LookBack {
        unread: 50,
        ..LookBack::default()
    };

    assert_eq!(views::look_back(&back)["unread"], 50);
}

fn on_day_case() -> Case {
    let back = LookBack {
        from: 3600,
        ..LookBack::default()
    };
    let json = json!({"days": [views::look_back(&back)], "partial": false});
    let full = Ok(Brought::on_day((vec![back], false)));
    let empty = Ok(Brought::on_day((Vec::new(), false)));
    let told = told("onday", json, json!({"days": [], "partial": false}));
    case(Kind::OnDay, full, empty, told)
}

fn described_case() -> Case {
    let songs = vec![song("s1"), song("s2")];
    let json = Value::from(songs.iter().map(views::song).collect::<Vec<_>>());
    let full = Ok(Brought::described(songs));
    let empty = Ok(Brought::described(Vec::new()));
    let told = told("described", json, Value::Array(Vec::new()));
    Case {
        songs: &SONGS,
        hearts: &SONGS,
        ..case(Kind::Describe, full, empty, told)
    }
}

fn found_case() -> Case {
    let hits = Hits {
        songs: vec![song("s1")],
        albums: vec![album("al1")],
        artists: vec![artist("ar1")],
    };
    let json = views::hits(&hits);
    let full = Ok(Brought::found(hits));
    let empty = Ok(Brought::found(Hits::default()));
    let told = told("found", json, views::hits(&Hits::default()));
    Case {
        songs: &["s1"],
        hearts: &["al1", "ar1", "s1"],
        ..case(Kind::Find, full, empty, told)
    }
}

fn albums_cases() -> [Case; 3] {
    let list = || vec![album("al1"), album("al2")];
    let json = |name| told(name, views::albums(&list()), views::albums(&[]));
    let cases = [
        case(
            Kind::Albums,
            Ok(Brought::albums(list())),
            Ok(Brought::albums(Vec::new())),
            json("albums"),
        ),
        case(
            Kind::Later,
            Ok(Brought::later(list())),
            Ok(Brought::later(Vec::new())),
            json("later"),
        ),
        case(
            Kind::Unheard,
            Ok(Brought::unheard(list())),
            Ok(Brought::unheard(Vec::new())),
            json("unheard"),
        ),
    ];
    cases.map(|one| Case {
        hearts: &["al1", "al2"],
        ..one
    })
}

fn genres_case() -> Case {
    let genres = vec![Genre {
        name: "Jazz".into(),
        ..Genre::default()
    }];
    let json = views::genres(&genres);
    let full = Ok(Brought::genres(genres));
    let empty = Ok(Brought::genres(Vec::new()));
    let told = told("genres", json, views::genres(&[]));
    case(Kind::Genres, full, empty, told)
}

fn outputs_case() -> Case {
    let outputs = vec![OutputDevice {
        id: "alsa:pipewire".into(),
        name: "PipeWire".into(),
        is_default: false,
        channels: 2,
        alone: false,
    }];
    let json = views::outputs(&outputs);
    let full = Ok(Brought::outputs(outputs));
    let empty = Ok(Brought::outputs(Vec::new()));
    let told = told("outputs", json, views::outputs(&[]));
    case(Kind::Outputs, full, empty, told)
}

fn artist_case() -> Case {
    let page = ArtistPage {
        artist: artist("ar1"),
        albums: vec![album("al1")],
        info: ArtistInfo {
            similar: vec![artist("ar2")],
            ..ArtistInfo::default()
        },
        top: vec![song("s1")],
    };
    let json = views::artist_page(&page);
    let full = Ok(Brought::artist(page));
    let empty = Ok(Brought::artist(ArtistPage::default()));
    let told = told("artist", json, views::artist_page(&ArtistPage::default()));
    // The top songs are not kept: playing one asks the library.
    Case {
        hearts: &["al1", "ar1", "ar2", "s1"],
        ..case(Kind::Artist, full, empty, told)
    }
}

fn way_case() -> Case {
    let json = |songs: Vec<Value>| serde_json::json!({ "songs": songs, "same": false });
    let full = Ok(Brought::way(Way::Songs(SONGS.map(song).to_vec())));
    let empty = Ok(Brought::way(Way::Songs(Vec::new())));
    let listed = SONGS.map(|id| views::song(&song(id))).to_vec();
    let told = told("way", json(listed), json(Vec::new()));
    Case {
        songs: &SONGS,
        hearts: &SONGS,
        ..case(Kind::Way, full, empty, told)
    }
}

fn playlists_cases() -> [Case; 2] {
    let list = || Playlist {
        id: "p1".into(),
        ..Playlist::default()
    };
    let json = views::playlists(&[list()]);
    let lists = case(
        Kind::Playlists,
        Ok(Brought::playlists(vec![list()])),
        Ok(Brought::playlists(Vec::new())),
        told("playlists", json, views::playlists(&[])),
    );

    let songs = vec![song("s1"), song("s2")];
    let json = views::playlist_page(&list(), &songs);
    let one = case(
        Kind::Playlist,
        Ok(Brought::playlist((list(), songs))),
        Ok(Brought::playlist((list(), Vec::new()))),
        told("playlist", json, views::playlist_page(&list(), &[])),
    );
    let one = Case {
        songs: &SONGS,
        hearts: &SONGS,
        ..one
    };
    [lists, one]
}

fn picks_case() -> Case {
    let picks = vec![(Reason::Often, album("al1"))];
    let json = views::picks(&picks);
    let full = Ok(Brought::picks(picks));
    let empty = Ok(Brought::picks(Vec::new()));
    let told = told("picks", json, views::picks(&[]));
    Case {
        hearts: &["al1"],
        ..case(Kind::Picks, full, empty, told)
    }
}

fn lately_case() -> Case {
    let (heard, added) = (vec![album("al1")], vec![album("al2")]);
    let json = views::lately(&heard, &added);
    let full = Ok(Brought::lately((heard, added)));
    let empty = Ok(Brought::lately((Vec::new(), Vec::new())));
    let told = told("lately", json, views::lately(&[], &[]));
    Case {
        hearts: &["al1", "al2"],
        ..case(Kind::Lately, full, empty, told)
    }
}

fn lyrics_case() -> Case {
    let lyrics = Lyrics {
        lines: vec![Line {
            at_s: Some(1.0),
            text: "la".into(),
            ..Default::default()
        }],
    };
    let json = views::lyrics("s1", &lyrics);
    let full = Ok(Brought::lyrics(("s1".into(), lyrics)));
    let empty = Ok(Brought::lyrics(("s1".into(), Lyrics::default())));
    let told = told("lyrics", json, views::lyrics("s1", &Lyrics::default()));
    case(Kind::Lyrics, full, empty, told)
}

fn notes_case() -> Case {
    let json = views::album_notes("al1", "Words");
    let full = Ok(Brought::album_notes(("al1".into(), "Words".into())));
    let empty = Ok(Brought::album_notes(("al1".into(), String::new())));
    let told = told("albumnotes", json, views::album_notes("al1", ""));
    case(Kind::AlbumNotes, full, empty, told)
}

fn wave_case() -> Case {
    let json = views::wave("s1", &[0.5]);
    let full = Ok(Brought::wave(("s1".into(), vec![0.5])));
    let empty = Ok(Brought::wave(("s1".into(), Vec::new())));
    let told = told("wave", json, views::wave("s1", &[]));
    case(Kind::Wave, full, empty, told)
}

fn fine_wave_case() -> Case {
    let fine = klang_player::FineWave {
        rate: 50,
        low: "A/".into(),
        mid: "AA".into(),
        high: "AA".into(),
    };
    let json = views::fine_wave("s1", Some(&fine));
    let full = Ok(Brought::fine_wave(("s1".into(), Some(fine))));
    let empty = Ok(Brought::fine_wave(("s1".into(), None)));
    let told = told("wavefine", json, views::fine_wave("s1", None));
    case(Kind::WaveFine, full, empty, told)
}

fn grid_case() -> Case {
    let beats = klang_player::SongBeats {
        bpm: 120.0,
        confidence: 0.9,
        downbeats: vec![0.5],
        loudness_db: vec![-12.0],
        keys: Vec::new(),
    };
    let json = views::grid("s1", Some(&beats));
    let full = Ok(Brought::grid(("s1".into(), Some(beats))));
    let empty = Ok(Brought::grid(("s1".into(), None)));
    let told = told("grid", json, views::grid("s1", None));
    case(Kind::Grid, full, empty, told)
}

/// Tells nothing: the player gets the order.
fn smooth_case() -> Case {
    let full = Ok(Brought::smoothed(vec![song("s1"), song("s2")]));
    let empty = Ok(Brought::smoothed(Vec::new()));
    Case {
        songs: &SONGS,
        ..case(Kind::Smooth, full, empty, None)
    }
}

fn suggestions_case() -> Case {
    let songs = vec![song("s1"), song("s2")];
    let json = views::suggestions("p1", &songs);
    let full = Ok(Brought::suggestions(("p1".into(), songs)));
    let empty = Ok(Brought::suggestions(("p1".into(), Vec::new())));
    let told = told("suggestions", json, views::suggestions("p1", &[]));
    Case {
        songs: &SONGS,
        hearts: &SONGS,
        ..case(Kind::Suggestions, full, empty, told)
    }
}

fn radio_case() -> Case {
    let full = Ok(Brought::seeds(vec![song("s1"), song("s2")]));
    let empty = Ok(Brought::seeds(Vec::new()));
    Case {
        songs: &SONGS,
        ..case(Kind::Radio, full, empty, None)
    }
}

fn stations_case() -> Case {
    let listed = vec![Listed {
        station: Station::Mixed,
        songs: Some(20),
    }];
    let json = views::stations(&listed);
    let full = Ok(Brought::stations(listed));
    let empty = Ok(Brought::stations(Vec::new()));
    let told = told("stations", json, views::stations(&[]));
    case(Kind::Stations, full, empty, told)
}

fn tune_case() -> Case {
    let full = Ok(Brought::tuned((
        Station::Mixed,
        vec![song("s1"), song("s2")],
    )));
    let empty = Ok(Brought::tuned((Station::Mixed, Vec::new())));
    Case {
        songs: &SONGS,
        ..case(Kind::Tune, full, empty, None)
    }
}

fn radios_case() -> Case {
    let listed = vec![InternetRadio {
        id: "r1".into(),
        name: "Radio one".into(),
        ..InternetRadio::default()
    }];
    let json = views::radios(&listed);
    let full = Ok(Brought::radios(listed));
    let empty = Ok(Brought::radios(Vec::new()));
    let told = told("radios", json, views::radios(&[]));
    case(Kind::Radios, full, empty, told)
}

/// One town in Germany with one station.
fn directory() -> RadioDirectory {
    let mut directory = RadioDirectory::default();
    directory.places.push(RadioPlace {
        id: "town/DE/Hamburg".into(),
        kind: RadioKind::Town,
        name: "Hamburg".into(),
        german: None,
        country: "DE".into(),
        lat: 53.5,
        lon: 10.0,
        stations: vec![0],
    });
    directory.stations.push(RadioStation {
        also: Vec::new(),
        id: "u1".into(),
        name: "Harbour".into(),
        url: "https://radio.invalid/u1".into(),
        wire: RadioWire::Secure,
        codec: "MP3".into(),
        bitrate: 128,
        tags: "pop, local".into(),
        country: "DE".into(),
        popularity: 1,
        place: 0,
    });
    directory
}

fn places_case() -> Case {
    let full_json = views::places(&directory(), Lang::English);
    let empty_json = views::places(&RadioDirectory::default(), Lang::English);
    let full = Ok(Brought::places(&directory(), Lang::English));
    let empty = Ok(Brought::places(&RadioDirectory::default(), Lang::English));
    let told = told("places", full_json, empty_json);
    case(Kind::Places, full, empty, told)
}

fn place_case() -> Case {
    let mut bare = directory();
    bare.places[0].stations.clear();
    let full_json = views::place(&directory(), &directory().places[0]);
    let empty_json = views::place(&bare, &bare.places[0]);
    let full = Ok(Brought::place(&directory(), &directory().places[0]));
    let empty = Ok(Brought::place(&bare, &bare.places[0]));
    let told = told("place", full_json, empty_json);
    case(Kind::Place, full, empty, told)
}

fn hits_case() -> Case {
    let (full, empty) = (directory(), RadioDirectory::default());
    // A list made by hand has no words to search by.
    let hit = RadioFound {
        places: vec![0],
        stations: vec![0],
    };
    let none = RadioFound::default();
    let full_json = views::place_hits(&full, "u", &hit);
    let empty_json = views::place_hits(&empty, "u", &none);
    let told = told("placehits", full_json, empty_json);
    let full = Ok(Brought::place_hits(&full, "u", &hit));
    let empty = Ok(Brought::place_hits(&empty, "u", &none));
    case(Kind::FindPlaces, full, empty, told)
}

fn headphones_case() -> Case {
    let hit = Headphone {
        id: "example::one".into(),
        vendor: "Example".into(),
        model: "One".into(),
        profiles: Vec::new(),
    };
    let hits = std::slice::from_ref(&hit);
    let (full_json, empty_json) = (views::headphones("o", hits), views::headphones("o", &[]));
    let full = Ok(Brought::headphones("o", hits));
    let empty = Ok(Brought::headphones("o", &[]));
    let told = told("headphones", full_json, empty_json);
    case(Kind::FindHeadphones, full, empty, told)
}

/// Told by the core, as the list stands when it arrives.
fn kept_case() -> Case {
    let (full, empty) = (Ok(Brought::kept(1)), Ok(Brought::kept(0)));
    let none = || serde_json::json!([]);
    case(Kind::Kept, full, empty, told("kept", none(), none()))
}

#[test]
fn a_place_shows_encrypted_stations_first_and_no_address() {
    let mut list = directory();
    let mut plain = list.stations[0].clone();
    (plain.id, plain.wire, plain.url) = ("u0".into(), RadioWire::Plain, "http://x.invalid".into());
    list.stations.push(plain);
    list.places[0].stations = vec![1, 0];

    let shown = views::place(&list, &list.places[0]);
    assert_eq!(
        shown,
        serde_json::json!({"id": "town/DE/Hamburg", "stations": [
            {"id": "u1", "name": "Harbour", "tags": ["pop", "local"], "codec": "MP3",
             "bitrate": 128, "secure": true},
            {"id": "u0", "name": "Harbour", "tags": ["pop", "local"], "codec": "MP3",
             "bitrate": 128, "secure": false},
        ]})
    );
}

#[test]
fn a_place_is_named_in_the_readers_language() {
    let mut list = directory();
    list.places[0].german = Some("Hansestadt".into());
    let name = |lang| views::places(&list, lang)[0]["name"].clone();
    assert_eq!(name(Lang::German), "Hansestadt");
    assert_eq!(name(Lang::English), "Hamburg");
}

fn cases() -> Vec<Case> {
    let mut cases = vec![
        catalog_case(),
        shelf_case(Kind::Shelf),
        shelf_case(Kind::Album),
        history_case(),
        heard_case(),
        on_day_case(),
        diary_case(),
        described_case(),
        found_case(),
        genres_case(),
        outputs_case(),
        artist_case(),
        way_case(),
        picks_case(),
        lately_case(),
        lyrics_case(),
        notes_case(),
        wave_case(),
        fine_wave_case(),
        grid_case(),
        radio_case(),
        smooth_case(),
        suggestions_case(),
        stations_case(),
        tune_case(),
        radios_case(),
        places_case(),
        place_case(),
        hits_case(),
        headphones_case(),
        kept_case(),
    ];
    cases.extend(albums_cases());
    cases.extend(playlists_cases());
    cases
}

/// A core without a player that keeps a mark, "no heart", on every id of the cases.
fn core() -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    for id in IDS {
        let song = Song {
            id: id.into(),
            ..Song::default()
        };
        core.marks.playing(1, &song);
    }
    core.marks.take_update();
    core.set_setting("radio-browser", "true").unwrap();
    core.set_setting("opra", "true").unwrap();
    core.pending.clear();
    (dir, core)
}

fn arrive(core: &mut Core, kind: Kind, loaded: Loaded) -> Vec<String> {
    let ticket = core.book.ticket(kind);
    let updates = core.take(Arrived::Load(ticket, loaded));
    updates.iter().map(shown).collect()
}

/// The ids a heart is shown for since the last ask.
fn hearts(core: &mut Core) -> BTreeSet<String> {
    let Some(Update::Set { property, value }) = core.marks.take_update() else {
        return BTreeSet::new();
    };
    assert_eq!(property, Property::Player(Live::Marks));
    let marks: Value = serde_json::from_str(value.text()).unwrap();
    let marks = marks.as_object().unwrap().iter();
    let hearted = marks.filter(|(_, mark)| mark["starred"] == true);
    hearted.map(|(id, _)| id.clone()).collect()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn report(outcome: Outcome) -> String {
    format!("loaded {outcome:?}")
}

#[test]
fn every_kind_tells_then_reports_and_keeps_songs_and_hearts() {
    for one in cases() {
        let kind = one.kind;
        let (_dir, mut core) = core();
        let updates = arrive(&mut core, kind, one.full);

        let mut wanted: Vec<String> = one.told.into_iter().map(|(full, _)| full).collect();
        wanted.push(report(Outcome::Ok));
        assert_eq!(updates, wanted, "{kind:?}");
        let songs: BTreeSet<String> = core.songs.keys().cloned().collect();
        assert_eq!(songs, set(one.songs), "{kind:?}");
        assert_eq!(hearts(&mut core), set(one.hearts), "{kind:?}");
    }
}

#[test]
fn every_kind_with_nothing_reports_empty() {
    for one in cases() {
        let kind = one.kind;
        let (_dir, mut core) = core();
        let updates = arrive(&mut core, kind, one.empty);

        let mut wanted: Vec<String> = one.told.into_iter().map(|(_, empty)| empty).collect();
        wanted.push(report(Outcome::Empty));
        assert_eq!(updates, wanted, "{kind:?}");
    }
}

#[test]
fn songs_put_into_a_playlist_are_always_ok() {
    let (_dir, mut core) = core();
    let updates = arrive(&mut core, Kind::ToPlaylist, Ok(Brought::added()));
    assert_eq!(updates, [report(Outcome::Ok)]);
}

/// The editor's page is no list of rows: it is never empty.
#[test]
fn the_rules_of_a_playlist_are_always_ok() {
    let page = RulesPage {
        name: "Jazz".to_string(),
        rules: None,
        editable: true,
        bpm: false,
        plain: None,
    };
    let json = views::rules("", &page);
    let (_dir, mut core) = core();
    let updates = arrive(&mut core, Kind::Rules, Ok(Brought::rules("", &page)));
    assert_eq!(updates, [format!("rules {json}"), report(Outcome::Ok)]);
}

/// `ToPlaylist` and `Rules` have their own tests: they bring no rows.
#[test]
fn no_kind_is_left_out() {
    let tried = cases().into_iter().map(|one| one.kind.name());
    let own = [Kind::ToPlaylist.name(), Kind::Rules.name()];
    let tried: BTreeSet<&str> = tried.chain(own).collect();
    let all: BTreeSet<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(tried, all);
}

#[test]
fn every_kind_that_failed_says_why() {
    for &kind in Kind::ALL {
        let (_dir, mut core) = core();
        let updates = arrive(&mut core, kind, Err(WHY.into()));

        let failed = report(Outcome::Failed(WHY.into()));
        assert_eq!(updates, [format!("trouble {WHY}"), failed], "{kind:?}");
    }
}

#[test]
fn the_catalog_keeps_the_sounds() {
    let (_dir, mut core) = core();
    arrive(&mut core, Kind::Catalog, Ok(Brought::catalog(sounds())));
    assert_eq!(core.sounds, sounds());
}

/// An artist only on others' albums still has a page: its popular songs.
#[test]
fn an_artist_without_albums_but_with_songs_is_no_empty_page() {
    let page = ArtistPage {
        top: vec![Song::default()],
        ..ArtistPage::default()
    };
    assert_eq!(Brought::artist(page).outcome, Outcome::Ok);
}
