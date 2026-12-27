//! The play queue the server keeps: what is sent and what is read.

use super::*;

const PLAY_QUEUE: &str = include_str!("../../tests/fixtures/playqueue.json");

#[test]
fn the_kept_queue_is_read() {
    let fake = Fake::default().json("getPlayQueue", PLAY_QUEUE);
    let queue = fake.client().play_queue().unwrap().expect("a queue");

    let ids: Vec<&str> = queue.songs.iter().map(|song| song.id.as_str()).collect();
    assert_eq!(ids, ["s-1", "s-2"]);
    assert_eq!(queue.current.as_deref(), Some("s-2"));
    assert_eq!(queue.position_s, 63.5);
    assert_eq!(queue.changed, "2026-12-26T18:22:10.123456789Z");
    assert_eq!(queue.changed_by, "klang (handy)");
}

#[test]
fn a_server_without_a_queue_has_none() {
    let fake = Fake::default().json("getPlayQueue", PING);

    assert_eq!(fake.client().play_queue(), Ok(None));
}

#[test]
fn saving_names_the_device_and_the_place_in_ms() {
    let fake = Fake::default()
        .json("savePlayQueue", PING)
        .json("ping", PING);
    let client = fake.client();
    let ids = ["s-1".to_string(), "s-2".to_string()];
    client
        .save_play_queue(&ids, Some("s-2"), 63.5, "geralt")
        .unwrap();

    assert_eq!(fake.params("id"), ["s-1", "s-2"]);
    assert_eq!(fake.param("current").as_deref(), Some("s-2"));
    assert_eq!(fake.param("position").as_deref(), Some("63500"));
    assert_eq!(fake.params("c"), ["klang (geralt)"]);

    // Every other call stays plain "klang".
    client.ping().unwrap();
    assert_eq!(fake.params("c"), ["klang"]);
}
