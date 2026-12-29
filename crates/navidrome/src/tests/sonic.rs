//! `findSonicPath`, the way between two songs.

use super::*;

const SONIC_PATH: &str = include_str!("../../tests/fixtures/sonicpath.json");

#[test]
fn a_sonic_path_asks_by_both_ends_and_gives_its_songs() {
    let fake = Fake::default().json("findSonicPath", SONIC_PATH);
    let songs = fake.client().sonic_path("s-1", "s-5", 6).unwrap();

    assert_eq!(fake.param("startSongId").as_deref(), Some("s-1"));
    assert_eq!(fake.param("endSongId").as_deref(), Some("s-5"));
    assert_eq!(fake.param("count").as_deref(), Some("6"));
    let ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["s-1", "s-2", "s-5"]);
}
