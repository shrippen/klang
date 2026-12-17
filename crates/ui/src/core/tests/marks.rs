//! Hearts, stars and the session bus, from the core's commands to what QML is told.

use super::*;
use crate::mpris::Wish;
use klang_player::Mark;

fn marks_of(updates: &[Update]) -> Option<Value> {
    let last = updates.iter().rev().find_map(|update| match update {
        Update::Browse(Browse::Marks(json)) => Some(json),
        _ => None,
    })?;
    serde_json::from_str(last).ok()
}

/// Polls until the marks say `wanted` of `id` (or the time is up).
fn wait_marks(core: &mut Core, id: &str, wanted: Value) {
    const TIMEOUT: Duration = Duration::from_secs(10);
    let start = Instant::now();
    let mut last = Value::Null;
    while start.elapsed() < TIMEOUT {
        if let Some(marks) = marks_of(&core.poll()) {
            last = marks[id].clone();
        }
        if last == wanted {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{last} instead of {wanted}");
}

/// What was marked is there when the server is asked again, and more than five stars is five.
#[test]
fn a_mark_reaches_the_library() {
    let (mut core, dir) = demo_core("marks");
    let song = core.library().unwrap().random(1).unwrap().remove(0);
    core.mark("song", &song.id, Mark::Rated(9));
    wait_marks(&mut core, &song.id, json!({"rating": 5}));

    let start = Instant::now();
    let rating = |core: &Core| core.library().unwrap().song(&song.id).unwrap().rating;
    while rating(&core) != 5 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rating(&core), 5);
    let _ = std::fs::remove_dir_all(dir);
}

/// Marked in another program while it waited in the queue.
#[test]
fn the_song_playing_is_asked_anew() {
    let (mut core, dir) = demo_core("marks-playing");
    let library = core.library().unwrap();
    let song = library.random(1).unwrap().remove(0);
    core.songs.insert(song.id.clone(), song.clone());
    library
        .mark(klang_player::Markable::Song, &song.id, Mark::Rated(2))
        .unwrap();
    core.play_from(std::slice::from_ref(&song.id), 0, After::Stop);
    let wanted = json!({"starred": song.starred, "rating": 2});
    wait_marks(&mut core, &song.id, wanted);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// The volume set on the bus moves the slider in the window.
#[test]
fn a_volume_from_the_bus_reaches_the_settings() {
    let (mut core, dir) = demo_core("bus-volume");
    let update = core.grant(&Wish::Volume(1.7));
    let Some(Update::Bus(Bus::Settings(json))) = update else {
        panic!("settings not told");
    };
    let settings: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(settings["output"]["volume"], 1.0);
    let _ = std::fs::remove_dir_all(dir);
}

/// The keys on the keyboard do what the buttons do.
#[test]
fn the_bus_pauses_skips_and_seeks() {
    let (mut core, dir) = demo_core("bus-keys");
    let songs = core.library().unwrap().random(2).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
    core.play_from(&ids, 0, After::Stop);
    let until = |core: &Core, what: &str, ok: &dyn Fn(&klang_player::Status) -> bool| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            let status = core.player.as_ref().unwrap().status();
            if ok(&status) {
                return status;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("{what}");
    };

    let status = until(&core, "plays", &|s| s.song.is_some());
    let now = super::super::remote::now(&status, 0.5, |_| String::new());
    let path = now.track.expect("a track").path;
    core.grant(&Wish::PlayPause);
    until(&core, "pauses", &|s| s.paused);
    core.grant(&Wish::SeekTo {
        track: path.clone(),
        at_s: 20.0,
    });
    until(&core, "seeks", &|s| s.position_s >= 19.0);
    core.grant(&Wish::SeekTo {
        track: "/another/track".into(),
        at_s: 60.0,
    });
    core.grant(&Wish::PlayPause);
    let status = until(&core, "goes on", &|s| !s.paused);
    assert!(status.position_s < 50.0, "sought in another track");
    core.grant(&Wish::Next);
    until(&core, "skips", &|s| {
        s.song.as_ref().is_some_and(|song| song.id == ids[1])
    });
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}
