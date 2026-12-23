//! The notice that klang plays on after its window was closed.

use super::*;
use crate::core::herald::SETTLE;
use crate::lang::Lang;
use crate::notify::{About, Message, Notifier};
use klang_player::Status;

type Told = async_channel::Receiver<Message>;

/// A demo core with a song heard, and its notices.
fn playing(name: &str) -> (Core, PathBuf, Told) {
    let (mut core, dir) = demo_core(name);
    let (notifier, told) = Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    let songs = core.library().unwrap().random(1).unwrap();
    core.play_from(std::slice::from_ref(&songs[0].id), 0, After::Stop);
    wait(&core, |s| s.song.is_some() && !s.paused);
    (core, dir, told)
}

fn wait(core: &Core, ok: impl Fn(&Status) -> bool) -> Status {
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

/// The notices about klang itself; those for songs are not the matter here.
fn notices(told: &Told) -> Vec<Message> {
    let all = std::iter::from_fn(|| told.try_recv().ok());
    all.filter(|message| message.about == About::Klang)
        .collect()
}

/// The window leaves, and the settle time passes.
fn close(core: &mut Core) {
    core.window_came();
    core.window_left();
    look(core);
}

fn look(core: &mut Core) {
    let status = core.player.as_ref().unwrap().status();
    core.plays_on(&status, Instant::now() + SETTLE);
}

fn end(mut core: Core, dir: PathBuf) {
    core.player = None;
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn it_is_said_once_after_the_settle_time() {
    let (mut core, dir, told) = playing("parting-once");
    core.herald.lang = Lang::German;
    core.window_left();
    core.poll();
    assert_eq!(notices(&told), [], "said at once");

    let start = Instant::now();
    let mut said = Vec::new();
    while said.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(20), "never said");
        std::thread::sleep(Duration::from_millis(20));
        core.poll();
        said = notices(&told);
    }
    assert!(start.elapsed() >= SETTLE - Duration::from_millis(500));
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].title, "klang spielt weiter");

    close(&mut core);
    assert_eq!(notices(&told), [], "said twice");
    end(core, dir);
}

#[test]
fn a_window_that_takes_the_place_keeps_it_unsaid() {
    let (mut core, dir, told) = playing("parting-back");
    core.window_left();
    core.window_came();
    look(&mut core);
    assert_eq!(notices(&told), []);
    end(core, dir);
}

#[test]
fn nothing_is_said_in_a_pause_or_silence_and_the_next_time_counts() {
    let (mut core, dir, told) = playing("parting-silent");
    core.with_player(|player| player.pause());
    wait(&core, |s| s.paused);
    close(&mut core);
    assert_eq!(notices(&told), [], "said while paused");

    core.with_player(|player| player.stop());
    wait(&core, |s| s.song.is_none());
    close(&mut core);
    assert_eq!(notices(&told), [], "said in silence");

    core.with_player(|player| player.resume());
    wait(&core, |s| s.song.is_some() && !s.paused);
    close(&mut core);
    assert_eq!(notices(&told).len(), 1);
    end(core, dir);
}

#[test]
fn the_setting_off_says_nothing() {
    let (mut core, dir, told) = playing("parting-off");
    core.set_setting("notify", "false").unwrap();
    close(&mut core);
    assert_eq!(notices(&told), []);
    end(core, dir);
}

/// A scene's voices are no song of the queue: looked at again once they are gone.
#[test]
fn a_scene_still_heard_is_waited_for() {
    let (mut core, dir, told) = playing("parting-scene");
    core.window_left();
    let mut status = core.player.as_ref().unwrap().status();
    status.scene = true;
    core.plays_on(&status, Instant::now() + SETTLE);
    assert_eq!(notices(&told), []);

    status.scene = false;
    core.plays_on(&status, Instant::now() + SETTLE);
    assert_eq!(notices(&told).len(), 1);
    end(core, dir);
}

/// A mode over an empty queue ends with its window: silence follows, so nothing is said.
#[test]
fn a_mode_that_gives_way_to_silence_says_nothing() {
    let (mut core, dir) = demo_core("parting-mode");
    let (notifier, told) = Notifier::unplugged();
    core.herald.notifier = Some(notifier);
    let songs = core.library().unwrap().random(2).unwrap();
    for song in &songs {
        core.songs.insert(song.id.clone(), song.clone());
    }
    let parts: Vec<Value> = songs.iter().map(|song| json!({"id": song.id})).collect();
    core.scene(&parts, 0.0);
    wait(&core, |s| s.song.is_some() && s.voices.len() == 2);

    core.window_left();
    let start = Instant::now();
    while start.elapsed() < SETTLE + Duration::from_secs(1) {
        core.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(notices(&told), []);
    end(core, dir);
}
