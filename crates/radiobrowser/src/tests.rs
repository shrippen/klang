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

/// A place "near" a town keeps its id as its busiest spot moves, and it is one.
#[test]
fn a_place_near_a_town_keeps_its_id() {
    // Both sides of Alice Springs, over 100 km out.
    let au = |id: &str, lat: f32, lon: f32| Record {
        country: "AU".into(),
        ..at(station(id, id), lat, lon)
    };
    let west = |id: &str| au(id, -24.5, 133.0);
    let north = |id: &str| au(id, -24.4, 133.0);
    let east = |id: &str| au(id, -24.5, 134.7);
    // Id and where it lies.
    let near = |records: Vec<Record>| -> Vec<(String, f32, f32)> {
        let places = crate::Directory::arrange(records).places;
        places
            .into_iter()
            .map(|place| (place.id, place.lat, place.lon))
            .collect()
    };

    let before = near(vec![west("a"), west("b"), north("c")]);
    let after = near(vec![west("a"), north("c"), north("d")]);
    assert!(before[0].0.starts_with("near/AU/"), "{before:?}");
    assert_eq!(before, after);
    assert_eq!(near(vec![west("a"), east("b")]), before);
    // The busier side turns: the point does not jump.
    assert_eq!(near(vec![west("a"), east("b"), east("c")]), before);
}

fn at(mut record: Record, lat: f32, lon: f32) -> Record {
    record.at = Some((lat, lon));
    record
}
