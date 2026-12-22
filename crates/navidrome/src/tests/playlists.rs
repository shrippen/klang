//! Editing playlists: the URLs that rename, delete, take out and reorder.

use super::*;

#[test]
fn a_playlist_is_renamed() {
    let fake = Fake::default().json("updatePlaylist", PING);
    fake.client().rename_playlist("pl-1", "Mornings").unwrap();

    assert_eq!(fake.endpoints(), ["updatePlaylist"]);
    assert_eq!(fake.param("playlistId").as_deref(), Some("pl-1"));
    assert_eq!(fake.param("name").as_deref(), Some("Mornings"));
}

#[test]
fn songs_are_taken_out_by_place() {
    let fake = Fake::default().json("updatePlaylist", PING);
    fake.client().remove_from_playlist("pl-1", &[3, 0]).unwrap();

    assert_eq!(fake.endpoints(), ["updatePlaylist"]);
    assert_eq!(fake.param("playlistId").as_deref(), Some("pl-1"));
    assert_eq!(fake.params("songIndexToRemove"), ["3", "0"]);
}

#[test]
fn a_new_order_replaces_the_songs() {
    let fake = Fake::default().json("createPlaylist", PLAYLIST);
    let ids = ["s-2".to_string(), "s-1".to_string()];
    fake.client().set_playlist_songs("pl-1", &ids).unwrap();

    assert_eq!(fake.endpoints(), ["createPlaylist"]);
    assert_eq!(fake.param("playlistId").as_deref(), Some("pl-1"));
    assert_eq!(fake.param("name"), None);
    assert_eq!(fake.params("songId"), ["s-2", "s-1"]);
}

#[test]
fn a_playlist_is_deleted() {
    let fake = Fake::default().json("deletePlaylist", PING);
    fake.client().delete_playlist("pl-1").unwrap();

    assert_eq!(fake.endpoints(), ["deletePlaylist"]);
    assert_eq!(fake.param("id").as_deref(), Some("pl-1"));
}
