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
