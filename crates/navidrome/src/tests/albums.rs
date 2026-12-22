//! Album orders and genres.

use super::*;

const GENRES: &str = include_str!("../../tests/fixtures/genres.json");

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
