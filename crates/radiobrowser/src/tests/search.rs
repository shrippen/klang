//! Words against places, countries, genres and names.

use super::{at, station};
use crate::Directory;

fn directory() -> Directory {
    let mut jazz = at(station("a", "Blue Note"), 48.137, 11.575);
    jazz.tags = "jazz,smooth".into();
    let mut zurich = at(station("b", "Zürich Eins"), 47.37, 8.55);
    zurich.country = "CH".into();
    zurich.clicks = 9;
    Directory::arrange(vec![jazz, zurich, station("c", "Überall")])
}

fn stations<'a>(directory: &'a Directory, words: &str) -> Vec<&'a str> {
    directory
        .search(words, 10)
        .stations
        .iter()
        .map(|&i| directory.stations[i].name.as_str())
        .collect()
}

fn places<'a>(directory: &'a Directory, words: &str) -> Vec<&'a str> {
    directory
        .search(words, 10)
        .places
        .iter()
        .map(|&i| directory.places[i].name.as_str())
        .collect()
}

#[test]
fn a_town_is_found_by_either_name_without_accents() {
    let directory = directory();
    for words in ["münchen", "munchen", "MUNICH"] {
        assert_eq!(places(&directory, words), ["Munich"], "{words}");
        assert_eq!(stations(&directory, words), ["Blue Note"], "{words}");
    }
}

#[test]
fn country_genre_and_name_are_found_and_all_words_must_fit() {
    let directory = directory();
    assert_eq!(stations(&directory, "schweiz"), ["Zürich Eins"]);
    assert_eq!(stations(&directory, "jazz"), ["Blue Note"]);
    assert_eq!(stations(&directory, "uberall"), ["Überall"]);
    assert_eq!(stations(&directory, "jazz münchen"), ["Blue Note"]);
    assert!(stations(&directory, "jazz schweiz").is_empty());
    assert!(stations(&directory, "  ").is_empty());
}

#[test]
fn the_busiest_come_first_and_the_limit_holds() {
    let directory = directory();
    let found = directory.search("i", 1);
    assert_eq!(found.stations.len(), 1);
    assert_eq!(directory.stations[found.stations[0]].id, "b");
}

#[test]
fn a_search_finds_other_spellings() {
    let mut hue = at(station("h", "Sóng"), 16.46, 107.59);
    hue.country = "VN".into();
    let mut cologne = at(station("k", "Welle"), 50.94, 6.96);
    cologne.tags = "news".into();
    let mut boston = at(station("u", "Harbor"), 42.36, -71.06);
    boston.country = "US".into();
    let mut kehl = at(station("g", "Grenzfunk"), 48.58, 7.75);
    kehl.country = "DE".into();
    let directory = Directory::arrange(vec![hue, cologne, boston, kehl]);

    assert_eq!(stations(&directory, "hue"), ["Sóng"]);
    assert_eq!(stations(&directory, "koeln"), ["Welle"]);
    // Taken apart: o and the two dots.
    assert_eq!(stations(&directory, "ko\u{308}ln"), ["Welle"]);
    assert_eq!(stations(&directory, "usa"), ["Harbor"]);
    assert!(stations(&directory, "deutschland").contains(&"Grenzfunk"));
}

#[test]
fn a_comma_is_as_a_space() {
    let directory = directory();
    for words in ["münchen, deutschland", "münchen,deutschland"] {
        assert_eq!(places(&directory, words), ["Munich"], "{words}");
    }
    assert!(places(&directory, ",").is_empty());
}
