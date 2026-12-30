//! From records to places.

use super::{at, station};
use crate::{Directory, Kind, Record, Wire};

/// The middle of Germany as geocoders give it: no town there.
const MIDDLE: (f32, f32) = (51.166, 10.451);
const HAMBURG: (f32, f32) = (53.551, 9.993);

fn arranged(records: Vec<Record>) -> Directory {
    Directory::arrange(records)
}

fn names(directory: &Directory) -> Vec<(&str, Kind, usize)> {
    directory
        .places
        .iter()
        .map(|p| (p.name.as_str(), p.kind, p.stations.len()))
        .collect()
}

#[test]
fn coordinates_near_each_other_are_one_town_with_its_german_name() {
    let directory = arranged(vec![
        at(station("a", "A"), 48.137, 11.575),
        at(station("b", "B"), 48.16, 11.6),
        at(station("c", "C"), HAMBURG.0, HAMBURG.1),
    ]);

    let munich = &directory.places[0];
    assert_eq!(
        (munich.name.as_str(), munich.german.as_deref()),
        ("Munich", Some("München"))
    );
    assert_eq!(munich.stations.len(), 2);
    assert_eq!(names(&directory)[1], ("Hamburg", Kind::Town, 1));
}

#[test]
fn stations_without_coordinates_are_somewhere_in_their_country() {
    let directory = arranged(vec![station("a", "A"), at(station("b", "B"), 0.0, 0.0)]);
    assert_eq!(names(&directory), [("Germany", Kind::Country, 2)]);
    assert_eq!(directory.places[0].german.as_deref(), Some("Deutschland"));
}

#[test]
fn many_stations_on_the_middle_of_a_country_are_somewhere_in_it() {
    let many = ["a", "b", "c"].map(|id| at(station(id, id), MIDDLE.0, MIDDLE.1));
    let directory = arranged(many.to_vec());
    assert_eq!(names(&directory), [("Germany", Kind::Country, 3)]);
}

#[test]
fn a_single_station_there_keeps_its_spot() {
    let directory = arranged(vec![at(station("a", "A"), MIDDLE.0, MIDDLE.1)]);
    assert_eq!(directory.places[0].kind, Kind::Town);
}

#[test]
fn a_large_town_in_the_middle_stays_a_town() {
    // Madrid lies in the middle of Spain.
    let many = ["a", "b", "c"].map(|id| {
        let mut record = at(station(id, id), 40.417, -3.704);
        record.country = "ES".into();
        record
    });
    assert_eq!(arranged(many.to_vec()).places[0].kind, Kind::Town);
}

#[test]
fn a_states_middle_is_somewhere_in_that_state() {
    let many: Vec<Record> = (0..10)
        .map(|i| {
            let mut record = at(station(&format!("s{i}"), &format!("S{i}")), 31.055, -97.564);
            record.country = "US".into();
            record.state = "Texas".into();
            record
        })
        .collect();
    let directory = arranged(many);
    assert_eq!(names(&directory), [("Texas", Kind::State, 10)]);
}

#[test]
fn washington_in_washington_dc_means_the_state() {
    let mut record = at(station("a", "A"), 38.907, -77.037);
    record.country = "US".into();
    record.state = "Washington".into();
    assert_eq!(
        names(&arranged(vec![record])),
        [("Washington", Kind::State, 1)]
    );
}

#[test]
fn one_station_in_several_formats_is_one_entry_with_the_best_address() {
    let variant = |id: &str, name: &str, url: &str, codec: &str, bitrate, clicks| {
        let mut record = station(id, name);
        record.homepage = "https://www.funk.invalid/live".into();
        (record.url, record.codec, record.bitrate, record.clicks) =
            (url.into(), codec.into(), bitrate, clicks);
        record
    };
    let directory = arranged(vec![
        variant(
            "a",
            "Funk | MP3 128k",
            "http://s.invalid/mp3",
            "MP3",
            128,
            5000,
        ),
        variant(
            "b",
            "Funk | AAC 192k",
            "https://s.invalid/aac",
            "AAC",
            192,
            500,
        ),
        variant(
            "c",
            "Funk (OPUS 24 kbit/s)",
            "https://s.invalid/opus",
            "OGG",
            24,
            200,
        ),
        variant("d", "Funk", "http://s.invalid/mp3/", "MP3", 128, 100),
        variant("e", "Funk Nova", "https://s.invalid/nova", "MP3", 128, 300),
    ]);

    let mut found: Vec<_> = directory
        .stations
        .iter()
        .map(|s| (s.name.as_str(), s.url.as_str(), s.wire, s.popularity))
        .collect();
    found.sort_by_key(|s| s.0);
    assert_eq!(
        found,
        [
            ("Funk", "https://s.invalid/aac", Wire::Secure, 5800),
            ("Funk Nova", "https://s.invalid/nova", Wire::Secure, 300),
        ]
    );
}

#[test]
fn hls_video_and_other_schemes_are_left_out_and_plain_is_marked() {
    let mut hls = station("a", "A");
    hls.hls = true;
    let mut list = station("b", "B");
    list.url = "https://radio.invalid/x.m3u8?k=1".into();
    let mut video = station("c", "C");
    video.codec = "AAC,H.264".into();
    let mut other = station("d", "D");
    other.url = "rtmp://radio.invalid/d".into();
    let mut plain = station("e", "E");
    plain.url = "http://radio.invalid/e".into();
    let mut nowhere = station("f", "F");
    nowhere.country = String::new();

    let directory = arranged(vec![hls, list, video, other, plain, nowhere]);
    assert_eq!(directory.stations.len(), 1);
    assert_eq!(directory.stations[0].wire, Wire::Plain);
}

#[test]
fn a_places_stations_come_busiest_first() {
    let clicked = |id: &str, clicks| {
        let mut record = station(id, id);
        record.clicks = clicks;
        record
    };
    let directory = arranged(vec![clicked("a", 1), clicked("b", 9), clicked("c", 4)]);
    let order: Vec<_> = directory.places[0]
        .stations
        .iter()
        .map(|&i| directory.stations[i].id.as_str())
        .collect();
    assert_eq!(order, ["b", "c", "a"]);
}

/// Which entry gives the id may change with the clicks: the others are named too.
#[test]
fn a_station_names_its_other_entries() {
    let entry = |id: &str, clicks: u32| {
        let mut record = station(id, "Hafenfunk");
        record.url = "https://radio.invalid/hafen".into();
        record.clicks = clicks;
        record
    };
    let directory = crate::Directory::arrange(vec![entry("a", 1), entry("b", 9), entry("c", 3)]);

    let [only] = &directory.stations[..] else {
        panic!("{:?}", directory.stations);
    };
    assert_eq!(only.id, "b");
    assert_eq!(only.also, ["a", "c"]);
}

/// Anyone may enter a station: an entry like the real one in name, land and page.
fn entry(id: &str, host: &str, bitrate: u32, clicks: u32) -> Record {
    let mut record = station(id, "Hafenfunk");
    record.homepage = "https://hafenfunk.invalid".into();
    record.url = format!("https://{host}/{id}");
    record.bitrate = bitrate;
    record.clicks = clicks;
    record
}

fn playing(records: Vec<Record>) -> String {
    let directory = arranged(records);
    assert_eq!(directory.stations.len(), 1, "one station");
    directory.stations[0].id.clone()
}

#[test]
fn an_unheard_entry_elsewhere_does_not_take_over_a_station() {
    let real = entry("real", "radio.invalid", 192, 50_000);
    let foreign = |clicks| entry("foreign", "elsewhere.invalid", 320, clicks);
    assert_eq!(playing(vec![real.clone(), foreign(0)]), "real");
    assert_eq!(playing(vec![foreign(4_999), real.clone()]), "real");
    // Many stations stream from one host, a stranger's among them.
    let beside = entry("beside", "radio.invalid", 320, 0);
    assert_eq!(playing(vec![real.clone(), beside]), "real");
    // With a tenth of the plays the better address wins.
    assert_eq!(playing(vec![real.clone(), foreign(5_000)]), "foreign");

    // The same address, only safer.
    let (mut plain, mut safe) = (real.clone(), real);
    plain.url = "http://radio.invalid/real".into();
    (safe.id, safe.clicks) = ("safe".into(), 0);
    assert_eq!(playing(vec![plain, safe]), "safe");
}

/// Nobody has played any: there is no one to take for the real one, the address decides.
#[test]
fn among_unheard_entries_the_better_address_plays() {
    let low = entry("low", "radio.invalid", 64, 0);
    let high = entry("high", "elsewhere.invalid", 320, 0);
    assert_eq!(playing(vec![low, high]), "high");
}

/// A tenth of few plays is soon faked: under a least number the most heard one plays.
#[test]
fn a_few_plays_are_not_enough() {
    let real = |clicks| entry("real", "radio.invalid", 192, clicks);
    let foreign = |clicks| entry("foreign", "elsewhere.invalid", 320, clicks);
    assert_eq!(playing(vec![real(10), foreign(1)]), "real");
    assert_eq!(playing(vec![real(500), foreign(99)]), "real");
    assert_eq!(playing(vec![real(500), foreign(100)]), "foreign");
}

/// Nearly as often played is no stranger, however few the plays.
#[test]
fn half_the_plays_are_enough() {
    let mut old = entry("old", "x.invalid", 192, 60);
    old.codec = "AAC+".into();
    let mp3 = entry("mp3", "y.invalid", 192, 50);
    assert_eq!(playing(vec![old, mp3]), "mp3");

    let mut plain = entry("plain", "x.invalid", 192, 99);
    plain.url = "http://x.invalid/plain".into();
    let safe = entry("safe", "y.invalid", 192, 98);
    assert_eq!(playing(vec![plain.clone(), safe]), "safe");
    let few = entry("few", "y.invalid", 192, 49);
    assert_eq!(playing(vec![plain, few]), "plain");
}

/// A port that speaks http need not speak https.
#[test]
fn the_same_address_over_https_only_on_its_usual_port() {
    let pair = |plain: &str, safe: &str| {
        let mut heard = entry("plain", "x.invalid", 192, 5_000);
        heard.url = plain.into();
        let mut other = entry("safe", "x.invalid", 192, 0);
        other.url = safe.into();
        playing(vec![heard, other])
    };
    let (plain, safe) = ("http://x.invalid:8000/s", "https://x.invalid:8000/s");
    assert_eq!(pair(plain, safe), "plain");
    assert_eq!(
        pair("http://x.invalid:443/s", "https://x.invalid:443/s"),
        "safe"
    );
    assert_eq!(
        pair("http://[2001:4860::1]/s", "https://[2001:4860::1]/s"),
        "safe"
    );
}

#[test]
fn each_entry_of_a_station_can_still_be_played() {
    let real = entry("real", "radio.invalid", 192, 200);
    let second = entry("second", "elsewhere.invalid", 320, 190);
    let directory = arranged(vec![real, second]);
    let station = &directory.stations[0];
    assert_eq!(station.id, "second");

    let through = directory.first_of(["gone", "real", "second"]).unwrap();
    assert_eq!(through.url, "https://radio.invalid/real");
    assert_eq!((through.id.as_str(), through.bitrate), ("second", 192));
    assert_eq!(&directory.first_of(["second"]).unwrap(), station);
    assert_eq!(directory.first_of(["unknown"]), None);
}
