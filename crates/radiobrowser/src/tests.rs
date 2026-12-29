//! Fixtures without a network: a local server, and records made here.

mod arrange;
mod client;
mod placing;
mod search;

use crate::record::Record;

/// A station that plays, in Germany, without a place.
fn station(id: &str, name: &str) -> Record {
    Record {
        id: id.into(),
        name: name.into(),
        url: format!("https://radio.invalid/{id}"),
        homepage: String::new(),
        country: "DE".into(),
        state: String::new(),
        at: None,
        tags: String::new(),
        codec: "MP3".into(),
        bitrate: 128,
        clicks: 1,
        hls: false,
    }
}

/// A place keeps its id however the list around it changes, and no two share one.
#[test]
fn a_place_keeps_its_id() {
    let hamburg = |id: &str| at(station(id, id), 53.551, 9.993);
    let ids = |records: Vec<Record>| -> Vec<String> {
        let mut ids: Vec<String> = crate::Directory::arrange(records)
            .places
            .into_iter()
            .map(|place| place.id)
            .collect();
        ids.sort();
        ids
    };
    let few = vec![hamburg("a"), station("b", "Nowhere")];
    let many = vec![
        hamburg("c"),
        at(station("d", "Near by"), 53.56, 10.01),
        station("e", "Nowhere else"),
        at(station("f", "South"), 48.137, 11.575),
    ];

    let before = ids(few);
    let after = ids(many);
    assert!(
        before.iter().all(|id| after.contains(id)),
        "{before:?} {after:?}"
    );
    let mut unique = after.clone();
    unique.dedup();
    assert_eq!(unique, after);
}

/// Id and where it lies, of every place.
fn lying(records: Vec<Record>) -> Vec<(String, f32, f32)> {
    let places = crate::Directory::arrange(records).places;
    places
        .into_iter()
        .map(|place| (place.id, place.lat, place.lon))
        .collect()
}

/// A town and the land far around it are one place, whichever has more stations.
#[test]
fn a_town_and_its_surroundings_are_one_place() {
    let au = |id: &str, lat: f32, lon: f32| Record {
        country: "AU".into(),
        ..at(station(id, id), lat, lon)
    };
    let town = |id: &str| au(id, -23.70, 133.88);
    // Over 100 km out, on two sides.
    let west = |id: &str| au(id, -24.5, 133.0);
    let east = |id: &str| au(id, -24.5, 134.7);
    let alice = vec![(
        "town/AU/Alice Springs@-23.70,133.88".into(),
        -23.697,
        133.884,
    )];

    assert_eq!(lying(vec![town("a"), town("b"), west("c")]), alice);
    assert_eq!(lying(vec![west("a"), west("b"), town("c")]), alice);
    assert_eq!(lying(vec![west("a"), east("b")]), alice);
}

/// Two towns 11 km apart: each its own place, whichever has more stations.
#[test]
fn neighbouring_towns_stay_two_places() {
    let siegen = |id: &str| at(station(id, id), 50.875, 8.024);
    let kreuztal = |id: &str| at(station(id, id), 50.968, 7.988);
    let sorted = |records| {
        let mut places = lying(records);
        places.sort_by(|a, b| a.0.cmp(&b.0));
        places
    };
    let both = vec![
        ("town/DE/Kreuztal@50.97,7.99".into(), 50.968, 7.988),
        ("town/DE/Siegen@50.88,8.02".into(), 50.875, 8.024),
    ];

    assert_eq!(sorted(vec![siegen("a"), siegen("b"), kreuztal("c")]), both);
    assert_eq!(
        sorted(vec![kreuztal("a"), kreuztal("b"), siegen("c")]),
        both
    );
}

/// Salem in Massachusetts and Salem in New Hampshire, 39 km apart.
#[test]
fn two_towns_of_one_name_stay_two_places() {
    let us = |id: &str, lat: f32, lon: f32| Record {
        country: "US".into(),
        ..at(station(id, id), lat, lon)
    };
    let places = lying(vec![us("a", 42.52, -70.896), us("b", 42.788, -71.201)]);

    let mut ids: Vec<_> = places.into_iter().map(|place| place.0).collect();
    ids.sort();
    assert_eq!(
        ids,
        ["town/US/Salem@42.52,-70.90", "town/US/Salem@42.79,-71.20"]
    );
}

/// A station of `country` at `at`.
fn abroad(id: &str, country: &str, (lat, lon): (f32, f32)) -> Record {
    Record {
        country: country.into(),
        ..at(station(id, id), lat, lon)
    }
}

/// Each station's country and the place it is in.
fn homes(records: Vec<Record>) -> Vec<(String, String)> {
    let directory = crate::Directory::arrange(records);
    let mut homes: Vec<_> = directory
        .stations
        .iter()
        .map(|s| (s.country.clone(), directory.places[s.place].id.clone()))
        .collect();
    homes.sort();
    homes
}

/// Each station of a point goes by its own country.
#[test]
fn two_countries_on_one_point_are_each_in_its_own_town() {
    let basel = (47.558, 7.588);
    let both = homes(vec![abroad("a", "CH", basel), abroad("b", "DE", basel)]);
    let [(_, swiss), (_, german)] = &both[..] else {
        panic!("{both:?}");
    };
    assert!(swiss.starts_with("town/CH/"), "{both:?}");
    assert!(german.starts_with("town/DE/"), "{both:?}");
}

fn at(mut record: Record, lat: f32, lon: f32) -> Record {
    record.at = Some((lat, lon));
    record
}
