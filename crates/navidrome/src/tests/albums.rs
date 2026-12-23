//! Album orders and genres.

use super::*;
use crate::model::{DiscTitle, Release};

const GENRES: &str = include_str!("../../tests/fixtures/genres.json");
const RELEASE: &str = include_str!("../../tests/fixtures/album-release.json");
const ALBUM_INFO: &str = include_str!("../../tests/fixtures/albuminfo2.json");

#[test]
fn descending_years_send_the_later_one_first() {
    let fake = Fake::default().json("getAlbumList2", ALBUMS);
    fake.client()
        .albums(AlbumOrder::Years(2019, 2010), 5, 0)
        .unwrap();

    assert_eq!(fake.param("type").as_deref(), Some("byYear"));
    assert_eq!(fake.param("fromYear").as_deref(), Some("2019"));
    assert_eq!(fake.param("toYear").as_deref(), Some("2010"));
}

#[test]
fn genre_order_sends_the_name() {
    let fake = Fake::default().json("getAlbumList2", ALBUMS);
    fake.client()
        .albums(AlbumOrder::Genre("Drum & Bass".into()), 5, 0)
        .unwrap();

    assert_eq!(fake.param("type").as_deref(), Some("byGenre"));
    assert_eq!(fake.param("genre").as_deref(), Some("Drum & Bass"));
    assert_eq!(fake.param("fromYear"), None);
}

#[test]
fn artist_and_rating_orders_send_their_type() {
    let fake = Fake::default().json("getAlbumList2", ALBUMS);
    let client = fake.client();
    client
        .albums(AlbumOrder::AlphabeticalByArtist, 5, 0)
        .unwrap();
    assert_eq!(fake.param("type").as_deref(), Some("alphabeticalByArtist"));

    client.albums(AlbumOrder::Highest, 5, 0).unwrap();
    assert_eq!(fake.param("type").as_deref(), Some("highest"));
}

#[test]
fn genres_give_their_counts() {
    let fake = Fake::default().json("getGenres", GENRES);
    let genres = fake.client().genres().unwrap();

    assert_eq!(genres.len(), 2);
    assert_eq!(genres[0].name, "Synthwave");
    assert_eq!((genres[0].album_count, genres[0].song_count), (5, 42));
}

#[test]
fn no_genres_is_an_empty_list() {
    let fake = Fake::default().json("getGenres", PING);

    assert!(fake.client().genres().unwrap().is_empty());
}

/// The album `body` answers with.
fn release_of(body: &str) -> Release {
    let fake = Fake::default().json("getAlbum", body);
    fake.client().album("al-9").unwrap().0.release
}

#[test]
fn an_album_says_what_release_it_is() {
    let release = release_of(RELEASE);

    assert_eq!(release.version, "Deluxe Edition");
    assert_eq!(release.types, ["Album", "EP"]);
    assert_eq!(release.labels, ["Tidewater", "Quill Self"]);
    assert_eq!(
        (release.original_year, release.year),
        (Some(1998), Some(2016))
    );
    let discs: Vec<(u32, &str)> = release
        .disc_titles
        .iter()
        .map(|disc| (disc.disc, disc.title.as_str()))
        .collect();
    assert_eq!(discs, [(1, "Studio"), (2, "Live at the Pier")]);
    assert_eq!(release.genres, ["Ambient", "Drone"]);
    assert_eq!(release.moods, ["slow", "cool"]);
    assert!(release.compilation);
}

#[test]
fn a_plain_album_has_no_release() {
    assert_eq!(release_of(ALBUM), Release::default());
}

/// Odd shapes and empty values are left out; the album still loads.
#[test]
fn odd_release_tags_never_fail_the_album() {
    let body = r#"{"subsonic-response":{"status":"ok","album":{"id":"al-9","name":"Odd",
        "version":7,"releaseTypes":"Album","recordLabels":[{"name":""},{"title":"x"},"y",{"name":"Kept"}],
        "originalReleaseDate":"1998","releaseDate":{"month":5,"year":0},
        "discTitles":[{"disc":"one","title":"a"},{"disc":2,"title":""},{"disc":3,"title":"Three"}],
        "genres":{"name":"Ambient"},"moods":[null,3,"","calm"],"isCompilation":"yes"}}}"#;
    let release = release_of(body);

    let kept = Release {
        labels: vec!["Kept".into()],
        disc_titles: vec![DiscTitle {
            disc: 3,
            title: "Three".into(),
        }],
        moods: vec!["calm".into()],
        ..Release::default()
    };
    assert_eq!(release, kept);
}

#[test]
fn album_notes_are_plain_text() {
    let fake = Fake::default().json("getAlbumInfo2", ALBUM_INFO);
    let notes = fake.client().album_notes("al-9").unwrap();

    assert_eq!(fake.param("id").as_deref(), Some("al-9"));
    assert_eq!(notes, "Recorded at night & by the water.");
}

#[test]
fn an_album_without_info_has_no_notes() {
    for body in [
        PING,
        r#"{"subsonic-response":{"status":"ok","albumInfo":{"notes":5}}}"#,
    ] {
        let fake = Fake::default().json("getAlbumInfo2", body);
        assert_eq!(fake.client().album_notes("al-9"), Ok(String::new()));
    }
}
