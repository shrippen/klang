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
        "http://fritz.box/x",
        "http://nas.fritz.box:8000/x",
        "http://speedport.ip/x",
        "http://nas.home.arpa/x",
        "http://nas.home/x",
        "http://nas.intranet/x",
        "http://100.64.0.1/x",
        "http://100.127.255.1/x",
        "http://0.1.2.3/x",
        "http://[::192.168.1.1]/x",
        "http://[64:ff9b::c0a8:101]/x",
        "http://[64:ff9b:1::1]/x",
        "http://[2002:c0a8:101::]/x",
        "http://[fe80::1]/x",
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
    for (n, url) in [
        "http://100.128.0.1/x",
        "http://[64:ff9b::5db8:d822]/x",
        "http://[2002:5db8:d822::]/x",
    ]
    .into_iter()
    .enumerate()
    {
        let mut record = station(&n.to_string(), "P");
        record.url = url.into();
        assert_eq!(Directory::arrange(vec![record]).stations.len(), 1, "{url}");
    }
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

fn entry(id: &str, name: &str, url: &str, home: &str) -> Record {
    let mut record = station(id, name);
    (record.url, record.homepage) = (url.into(), home.into());
    record
}

fn names_after(records: Vec<Record>) -> Vec<String> {
    let directory = Directory::arrange(records);
    let mut names: Vec<_> = directory.stations.into_iter().map(|s| s.name).collect();
    names.sort();
    names
}

#[test]
fn one_wrong_address_does_not_chain_two_stations() {
    let three = "https://s.invalid/drs3.mp3";
    let four = "https://s.invalid/drs4.mp3";
    let home = "https://srf.invalid/4";
    let names = names_after(vec![
        entry("a", "Radio SRF 3", three, "https://srf.invalid/3"),
        // Carries the other's address.
        entry("b", "SRF 4 News", three, home),
        entry("c", "SRF 4 News", four, home),
        entry("d", "SRF 4 News", four, ""),
    ]);
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn one_address_with_one_name_spelled_two_ways_is_one_station() {
    let url = "https://s.invalid/live";
    let names = names_after(vec![
        entry("a", "Radio SRF 3", url, ""),
        entry("b", "SRF3 FM", url, "https://srf.invalid/"),
    ]);
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn a_host_many_share_is_no_home_page() {
    let names = names_after(vec![
        entry(
            "a",
            "Radio City",
            "https://a.invalid/",
            "https://facebook.com/citymuc",
        ),
        entry(
            "b",
            "Radio City",
            "https://b.invalid/",
            "https://facebook.com/cityhh",
        ),
        entry(
            "c",
            "Schlager",
            "https://c.invalid/",
            "https://many.invalid/?page=1",
        ),
        entry(
            "d",
            "Schlager",
            "https://d.invalid/",
            "https://many.invalid/?page=2",
        ),
    ]);
    assert_eq!(names.len(), 4, "{names:?}");
}

#[test]
fn a_number_after_the_question_mark_tells_two_stations_apart() {
    let names = names_after(vec![
        entry("a", "Funk", "https://s.invalid/play?id=1", ""),
        entry("b", "Funk", "https://s.invalid/play?id=2", ""),
    ]);
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn a_name_stays_what_is_not_set_apart_as_a_format() {
    let kept = |name: &str| names_after(vec![station("a", name)]).remove(0);
    for (name, bare) in [
        ("LRT Opus (MP3 128k)", "LRT Opus"),
        ("Rock-Opus", "Rock-Opus"),
        ("LRT Opus 128k", "LRT Opus 128k"),
        ("Radio 24 MP3", "Radio 24 MP3"),
        ("Funk - 128 kbps", "Funk"),
        ("Funk | DLF | AAC 192k", "Funk | DLF"),
        ("Funk MP3 128k", "Funk"),
    ] {
        assert_eq!(kept(name), bare, "{name}");
    }
}

#[test]
fn regions_of_one_name_keep_their_order() {
    let places = || {
        let records = ["Lima", "Almaty", "Lima Region"].map(|state| {
            let country = if state == "Almaty" { "KZ" } else { "PE" };
            named(&format!("Welle {state}"), country, state)
        });
        let directory = Directory::arrange(records.to_vec());
        let mut places: Vec<_> = directory
            .places
            .iter()
            .map(|p| (p.name.clone(), p.lat.to_bits()))
            .collect();
        places.sort();
        places
    };
    let first = places();
    for _ in 0..12 {
        assert_eq!(places(), first);
    }
}

#[test]
fn a_town_in_the_state_far_from_the_names_town_places_nothing() {
    for (name, country, state) in [
        ("Radio Hamburg", "DE", "München"),
        ("Fiebre Madrid", "ES", "Málaga"),
        ("Beat Waterford", "IE", "Dublin"),
    ] {
        assert_eq!(lands(name, country, state).0, Kind::Country, "{name}");
    }
    // Near each other: the name holds.
    assert_eq!(
        lands("Radio Offenbach", "DE", "Frankfurt am Main"),
        in_town("Offenbach")
    );
}

#[test]
fn a_small_or_doubtful_town_places_nothing() {
    // Under 50 000 people.
    assert_eq!(lands("Radio Lindau", "DE", "").0, Kind::Country);
    // Several towns of one name.
    assert_eq!(lands("Radio Springfield", "US", "").0, Kind::Country);
    // Under 500 000 people: too small for the state field alone.
    assert_eq!(lands("Radio Un", "FR", "Dijon").0, Kind::Country);
}

#[test]
fn a_point_far_from_every_town_is_not_near_one() {
    // In the North Sea, some 300 km from Germany's coast.
    let mut record = station("a", "Radio Meer");
    record.at = Some((55.5, 3.5));
    assert_eq!(
        Directory::arrange(vec![record]).places[0].kind,
        Kind::Country
    );
}

#[test]
fn text_taken_out_leaves_nothing_new_behind() {
    for name in [
        "<<b>b>Hi",
        "<<i>img src=x>Hi",
        "<\u{200b}b>Hi",
        "<\u{2060}b>Hi",
        "<<<b>b>b>Hi",
    ] {
        let entry =
            serde_json::json!({"stationuuid": "a", "name": name, "url": "https://r.invalid/"});
        assert_eq!(Record::read(&entry).unwrap().name, "Hi", "{name:?}");
    }
}
