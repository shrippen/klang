//! Where a station without coordinates is, going by its name and its state.

use super::station;
use crate::{Directory, Kind, Record};

fn named(name: &str, country: &str, state: &str) -> Record {
    let mut record = station(&name.replace(' ', "-"), name);
    record.country = country.into();
    record.state = state.into();
    record
}

fn lands(name: &str, country: &str, state: &str) -> (Kind, String) {
    let directory = Directory::arrange(vec![named(name, country, state)]);
    let place = &directory.places[0];

    (place.kind, place.name.clone())
}

fn in_town(town: &str) -> (Kind, String) {
    (Kind::Town, town.into())
}

#[test]
fn a_town_in_the_name_places_the_station() {
    assert_eq!(lands("Radio Hamburg", "DE", ""), in_town("Hamburg"));
    assert_eq!(
        lands("Hit Radio FFH Frankfurt", "DE", ""),
        in_town("Frankfurt am Main")
    );
    assert_eq!(lands("WNYC New York", "US", ""), in_town("New York City"));
    assert_eq!(lands("Radio München 2", "DE", ""), in_town("Munich"));
}

#[test]
fn a_name_that_may_mean_something_else_places_nothing() {
    for (name, country, state) in [
        // Another country's town.
        ("Radio Hamburg", "AT", ""),
        // Part of a word.
        ("Hamburger Welle", "DE", ""),
        // A word as well as a town.
        ("Radio Essen", "DE", ""),
        // Two towns.
        ("Hamburg und Berlin", "DE", ""),
        // Another place than the one of this name.
        ("Island Plantation Key", "US", ""),
        ("Hits East York", "GB", ""),
        // The state says elsewhere.
        ("Radio Hamburg", "DE", "Bayern"),
        // A country's name.
        ("Radio Panama", "PA", ""),
        // A province of the same name is more than the town.
        ("Radio Veracruz", "MX", ""),
    ] {
        let (kind, place) = lands(name, country, state);
        assert!(
            matches!(kind, Kind::Country | Kind::Region),
            "{name} {country} {state}: {kind:?} {place}"
        );
    }
}

#[test]
fn a_state_that_is_a_large_town_places_the_station() {
    assert_eq!(lands("Radio Un", "FR", "Paris"), in_town("Paris"));
    assert_eq!(lands("Radio Un", "DE", "Berlin"), in_town("Berlin"));
}

#[test]
fn a_region_in_the_state_is_somewhere_in_it() {
    assert_eq!(
        lands("Welle Eins", "DE", "Bayern"),
        (Kind::Region, "Bavaria".into())
    );
    assert_eq!(
        lands("Onda Uno", "ES", "Catalunya [Cataluña]"),
        (Kind::Region, "Catalonia".into())
    );
    // A province much larger than the town of its name.
    assert_eq!(lands("Onda Uno", "AR", "Córdoba").0, Kind::Region);

    let directory = Directory::arrange(vec![named("Welle Eins", "DE", "Bayern")]);
    let bavaria = &directory.places[0];
    assert_eq!(bavaria.german.as_deref(), Some("Bayern"));
    assert!((47.0..50.5).contains(&bavaria.lat) && (9.0..14.0).contains(&bavaria.lon));
}

#[test]
fn coordinates_no_town_is_near_are_somewhere_in_the_country() {
    // Chile's station with a point in western China.
    let mut record = named("Radio Lejos", "CL", "");
    record.at = Some((39.47, 75.99));
    let directory = Directory::arrange(vec![record]);
    assert_eq!(directory.places[0].kind, Kind::Country);
    assert_eq!(directory.stations.len(), 1);
}

#[test]
fn a_name_of_format_words_only_stays() {
    for name in [
        "(MP3)",
        "| MP3 128k",
        "- 128 kbps",
        "Radio Opus",
        "Radio HQ",
        "Radio 4K",
    ] {
        let directory = Directory::arrange(vec![station("a", name)]);
        assert_eq!(directory.stations[0].name, name);
    }
}

#[test]
fn one_name_in_two_states_is_two_stations() {
    let directory = Directory::arrange(vec![station_in("a", "Bayern"), station_in("b", "Hamburg")]);
    assert_eq!(directory.stations.len(), 2);
}

fn station_in(id: &str, state: &str) -> Record {
    let mut record = station(id, "Radio City");
    record.state = state.into();
    record
}

#[test]
fn addresses_of_this_network_are_left_out() {
    let refused = [
        "http://192.168.1.1/reboot",
        "http://localhost:9/x",
        "http://box.localhost/x",
        "http://fritz.box.local/x",
        "http://router/x",
        "http://127.1/x",
        "http://2130706433/x",
        "http://10.0.0.1:80@radio.invalid@172.16.0.1/x",
        "http://169.254.1.1/x",
        "http://[::1]/x",
        "http://[fd00::1]:8000/x",
        "http://[::ffff:192.168.0.1]/x",
        "http://",
        "http:///x",
        "http://radio.invalid/\u{1b}[2J",
    ];
    let records = refused.iter().map(|url| {
        let mut record = station(url, url);
        record.url = (*url).into();
        record
    });
    let directory = Directory::arrange(records.collect());
    let kept: Vec<_> = directory.stations.iter().map(|s| &s.url).collect();
    assert!(kept.is_empty(), "{kept:?}");

    let mut public = station("p", "P");
    public.url = "http://user@93.184.216.34:8000/live".into();
    assert_eq!(Directory::arrange(vec![public]).stations.len(), 1);
}

#[test]
fn one_path_and_one_name_are_one_station_whatever_the_query() {
    let of = |id: &str, name: &str, url: &str, home: &str| {
        let mut record = station(id, name);
        (record.url, record.homepage) = (url.into(), home.into());
        record
    };
    let directory = Directory::arrange(vec![
        of("a", "Funk Kultur", "https://s.invalid/k/stream.mp3", ""),
        of(
            "b",
            "Funk Kultur | DLF",
            "https://s.invalid/k/stream.mp3?agg=1",
            "https://funk.invalid/",
        ),
        // One path, told apart by the query: two names, two stations.
        of("c", "Funk Nova", "https://s.invalid/play?id=1", ""),
        of("d", "Funk Jazz", "https://s.invalid/play?id=2", ""),
    ]);
    assert_eq!(directory.stations.len(), 3);
}

#[test]
fn groups_found_apart_become_one() {
    let of = |id: &str, name: &str, url: &str, home: &str| {
        let mut record = station(id, name);
        (record.url, record.homepage) = (url.into(), home.into());
        record
    };
    let home = "https://funk.invalid/";
    let directory = Directory::arrange(vec![
        of("a", "Funk Kultur", "https://s.invalid/k.mp3", ""),
        of("b", "Funk Kultur | DLF", "https://s.invalid/k.aac", home),
        // Ties both: the home page of the second, the path of the first.
        of(
            "c",
            "Funk Kultur | DLF",
            "https://s.invalid/k.mp3?x=1",
            home,
        ),
    ]);
    assert_eq!(directory.stations.len(), 1);
}
