//! Hearts, stars and the session bus, from the core's commands to what QML is told.

use super::*;
use crate::mpris::Wish;
use klang_player::Mark;
use klang_wire::{Live, Property, Show, What};

fn marks_of(updates: &[Update]) -> Option<Value> {
    let marks = Property::Player(Live::Marks);
    let last = updates.iter().rev().find_map(|u| value_of(u, marks))?;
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
    core.mark(What::Song, &song.id, Mark::Rated(9));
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
    let update = update.expect("settings not told");
    let json = value_of(&update, Property::Player(Live::Settings)).expect("settings not told");
    let settings: Value = serde_json::from_str(json).unwrap();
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

/// Waits until the player's status is as wanted.
fn wait_status(core: &Core, ok: impl Fn(&klang_player::Status) -> bool) -> klang_player::Status {
    let start = Instant::now();
    loop {
        let status = core.player.as_ref().unwrap().status();
        if ok(&status) {
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "never came");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A mode's voices over a queue nothing was ever put in: the keys leave them alone.
#[test]
fn the_bus_does_not_seek_or_skip_a_mode() {
    let (mut core, dir) = demo_core("bus-scene");
    let songs = core.library().unwrap().random(2).unwrap();
    for song in &songs {
        core.songs.insert(song.id.clone(), song.clone());
    }
    let parts: Vec<Value> = songs.iter().map(|song| json!({"id": song.id})).collect();
    core.scene(&parts, 0.0);
    let status = wait_status(&core, |s| s.song.is_some() && s.voices.len() == 2);
    let now = super::super::remote::now(&status, 0.5, |_| String::new());
    assert!(!now.can_seek && !now.can_skip);

    core.grant(&Wish::SeekBy(40.0));
    core.grant(&Wish::Next);
    std::thread::sleep(Duration::from_millis(600));
    let status = core.player.as_ref().unwrap().status();
    assert_eq!(status.voices.len(), 2, "the scene ended");
    assert!(status.position_s < 30.0, "a voice was moved");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// A queue played to its end does not wait, and still the mode over it is one.
#[test]
fn a_mode_over_a_queue_at_its_end_is_left_alone() {
    let (mut core, dir) = demo_core("bus-scene-end");
    let songs = core.library().unwrap().random(3).unwrap();
    for song in &songs {
        core.songs.insert(song.id.clone(), song.clone());
    }
    core.play_from(std::slice::from_ref(&songs[0].id), 0, After::Stop);
    let status = wait_status(&core, |s| s.song.is_some() && s.length_s.is_some());
    core.with_player(|player| player.seek(status.length_s.unwrap() - 0.5));
    wait_status(&core, |s| s.song.is_none());

    let parts: Vec<Value> = songs[1..].iter().map(|s| json!({"id": s.id})).collect();
    core.scene(&parts, 0.0);
    let status = wait_status(&core, |s| s.song.is_some() && s.voices.len() == 2);
    assert_eq!(status.queue.waits(), None);
    let now = super::super::remote::now(&status, 0.5, |_| String::new());
    assert!(!now.can_seek && !now.can_skip);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// Silent, there is nothing to seek in: as the slider in the window.
#[test]
fn the_bus_does_not_seek_in_silence() {
    let (mut core, dir) = demo_core("bus-silence");
    let songs = core.library().unwrap().random(2).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
    core.play_from(&ids, 0, After::Stop);
    wait_status(&core, |s| s.song.is_some());
    core.grant(&Wish::Stop);
    let status = wait_status(&core, |s| s.song.is_none());
    let now = super::super::remote::now(&status, 0.5, |_| String::new());
    assert!(!now.can_seek, "offers a seek");

    core.grant(&Wish::SeekBy(2000.0));
    std::thread::sleep(Duration::from_millis(600));
    let status = core.player.as_ref().unwrap().status();
    assert_eq!(status.song, None, "music began");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// The symbol in the panel is told as the bus is, and its clicks count as the bus's keys.
#[test]
fn the_symbol_in_the_panel_is_told_and_heard() {
    let (mut core, dir) = demo_core("symbol");
    let (panel, told, ask) = crate::panel::Panel::unplugged();
    core.panel = Some(panel);
    core.connect();
    ask.send(Wish::Raise(Some("t1".into()), Show::Window))
        .unwrap();
    let raise = Update::Raise {
        show: Show::Window,
        token: Some("t1".into()),
    };
    assert!(core.poll().contains(&raise));

    let songs = core.library().unwrap().random(1).unwrap();
    core.play_from(std::slice::from_ref(&songs[0].id), 0, After::Stop);
    let status = wait_status(&core, |s| s.song.is_some());
    core.tell_bus(&status);
    assert!(told.try_iter().next().is_some(), "nothing told");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// "Connect" drops the player: the panel must not go on counting.
#[test]
fn the_bus_hears_that_the_player_is_gone() {
    let (mut core, dir) = demo_core("bus-gone");
    let (mpris, told) = crate::mpris::Mpris::unplugged();
    core.mpris = Some(mpris);
    core.connect();
    let first = told.try_recv().expect("nothing told");
    assert_eq!(first.track, None);
    assert!(!first.can_play);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// A song that begins behind another window reaches the notifier; in front, it does not.
#[test]
fn a_new_song_behind_the_window_is_shown() {
    let (mut core, dir) = demo_core("notify-new");
    let (notifier, told) = crate::notify::Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    let songs = core.library().unwrap().random(2).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();

    core.play_from(&ids[..1], 0, After::Stop);
    let status = wait_status(&core, |s| s.song.is_some());
    core.herald(&status);
    assert!(told.try_recv().is_err(), "told while in front");

    core.set_window(super::super::Window::Inactive);
    core.play_from(&ids[1..], 0, After::Stop);
    let status = wait_status(&core, |s| s.song.as_ref().is_some_and(|s| s.id == ids[1]));
    core.herald(&status);
    let message = told.try_recv().expect("nothing shown");
    assert_eq!(message.title, songs[1].title);
    core.herald(&status);
    assert!(told.try_recv().is_err(), "shown twice");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// A skip tells the new song once, when it sounds. (In the demo the next song is lined up,
/// so the moment the queue is ahead of the sound does not occur here; the decision no longer
/// looks at the queue's entry.)
#[test]
fn a_skip_tells_the_new_song_only() {
    let (mut core, dir) = demo_core("notify-skip");
    let (notifier, told) = crate::notify::Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    core.set_window(super::super::Window::Inactive);
    let songs = core.library().unwrap().random(3).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();

    core.play_from(&ids, 0, After::Stop);
    let status = wait_status(&core, |s| s.song.is_some());
    core.herald(&status);
    let first = told.try_recv().expect("nothing shown for the first song");
    assert_eq!(first.title, songs[0].title);

    core.with_player(|player| player.skip());
    let start = Instant::now();
    loop {
        let status = core.player.as_ref().unwrap().status();
        core.herald(&status);
        let sounds = status.song.as_ref().is_some_and(|s| s.id == ids[1]);
        assert!(start.elapsed() < Duration::from_secs(10), "no skip");
        if sounds {
            break;
        }
    }
    let titles: Vec<String> = std::iter::from_fn(|| told.try_recv().ok())
        .map(|message| message.title)
        .collect();
    assert_eq!(titles, vec![songs[1].title.clone()]);
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// A list laid over the song playing gives its entry a new key: same song, no new notice.
#[test]
fn a_list_over_the_same_song_tells_nothing() {
    let (mut core, dir) = demo_core("notify-over");
    let (notifier, told) = crate::notify::Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    core.set_window(super::super::Window::Inactive);
    let songs = core.library().unwrap().random(2).unwrap();
    let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();

    core.play_from(&ids, 0, After::Stop);
    let status = wait_status(&core, |s| s.song.is_some());
    core.herald(&status);
    assert!(told.try_recv().is_ok(), "nothing shown for the first song");

    core.play_from(&ids, 0, After::Stop);
    let first = status.queue.playing();
    let status = wait_status(&core, |s| s.song.is_some() && s.queue.playing() != first);
    core.herald(&status);
    assert!(told.try_recv().is_err(), "the song playing was told again");
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

/// `loadSounds` takes the songs as klang remembers them, not as the server has them.
#[test]
fn songs_remembered_do_not_take_a_mark_back() {
    let (mut core, dir) = demo_core("marks-sounds");
    let song = core.library().unwrap().random(1).unwrap().remove(0);
    core.songs.insert(song.id.clone(), song.clone());
    core.mark(What::Song, &song.id, Mark::Rated(4));
    wait_marks(&mut core, &song.id, json!({"rating": 4}));
    let start = Instant::now();
    while core.library().unwrap().song(&song.id).unwrap().rating != 4 {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }
    core.poll();
    core.load_sounds(std::slice::from_ref(&song.id));
    let updates = poll_reports(&mut core, 1);
    assert_eq!(marks_of(&updates), None);
    let _ = std::fs::remove_dir_all(dir);
}

/// A heart given in klang and taken back in another program: the playlist loaded after it
/// shows none.
#[test]
fn a_playlist_takes_a_heart_back() {
    let (mut core, dir) = demo_core("marks-playlist");
    let library = core.library().unwrap();
    let song = library.random(1).unwrap().remove(0);
    let list = library
        .create_playlist("Test", std::slice::from_ref(&song.id))
        .unwrap();
    core.mark(What::Song, &song.id, Mark::Starred);
    wait_marks(&mut core, &song.id, json!({"starred": true}));
    let start = Instant::now();
    while !library.song(&song.id).unwrap().starred {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(10));
    }

    library
        .mark(klang_player::Markable::Song, &song.id, Mark::Unstarred)
        .unwrap();
    // A load asked for before the core has settled the heart does not count: ask again.
    let start = Instant::now();
    let mut heart = Value::Null;
    while heart != json!({"starred": false}) && start.elapsed() < Duration::from_secs(5) {
        core.load_playlist(&list.id);
        let updates = poll_reports(&mut core, 1);
        heart = marks_of(&updates).map_or(heart, |marks| marks[&song.id].clone());
    }
    assert_eq!(heart, json!({"starred": false}));
    let _ = std::fs::remove_dir_all(dir);
}
