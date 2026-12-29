//! Songs added to the queue, where the wire's `Spot` says.

use std::time::{Duration, Instant};

use klang_player::KeyStore;

use super::super::Origin;
use super::*;

/// "Next" goes right after the song playing, "End" behind the list.
#[test]
fn songs_are_added_next_or_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.origin = Origin::Demo;
    core.connect();
    let songs = core.library().unwrap().random(4).unwrap();
    for song in &songs {
        core.songs.insert(song.id.clone(), song.clone());
    }
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();

    core.play_from(&ids[..2], 0, After::Stop, klang_wire::Guests::Never);
    core.queue_add(&ids[2..3], wire::Spot::Next);
    core.queue_add(&ids[3..], wire::Spot::End);

    let order = || -> Vec<String> {
        let status = core.player.as_ref().unwrap().status();
        let entries = status.queue.entries().iter();
        entries.map(|entry| entry.song.id.clone()).collect()
    };
    let start = Instant::now();
    while order().len() < 4 && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let order = order();
    core.player = None;

    assert_eq!(
        order,
        [&ids[0], &ids[2], &ids[1], &ids[3]].map(String::clone)
    );
}
