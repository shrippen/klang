//! A mode's ambience, as the window is told of it.

use super::*;

/// A mode's ambience is told by its mode's name, not as a song.
#[test]
fn the_status_names_the_ambience_and_no_song() {
    let (mut core, dir) = demo_core("ambience");
    core.ambience("feuer", 0.1);
    let player = core.player.as_ref().unwrap();
    let start = Instant::now();
    while player.status().ambience.is_none() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(20));
    }

    let told = crate::views::status(&player.status());
    assert_eq!(told["ambience"], "feuer");
    assert_eq!(told["song"], Value::Null);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// The media key pauses an ambience with no music under it, and starts it again.
#[test]
fn the_media_key_pauses_an_ambience_alone() {
    let (mut core, dir) = demo_core("ambience-key");
    core.ambience("feuer", 0.1);
    let until = |core: &Core, done: &dyn Fn(&klang_player::Status) -> bool| {
        let start = Instant::now();
        while !done(&core.player.as_ref().unwrap().status()) {
            assert!(start.elapsed() < Duration::from_secs(30), "never came");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    until(&core, &|status| status.ambience.is_some());

    core.grant(&crate::mpris::Wish::PlayPause);
    until(&core, &|status| status.paused);
    core.grant(&crate::mpris::Wish::PlayPause);
    until(&core, &|status| !status.paused);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}
