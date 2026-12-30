//! A core taken down and another one with its note, on the demo library.

use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::core::{After, Scratch};
use klang_player::{AirState, OnAir, Song};

/// Generous: a loaded machine.
const TIMEOUT: Duration = Duration::from_secs(60);
/// Where the song is when the first core ends.
const SECOND_S: f64 = 20.0;
const SLEEP_MIN: f64 = 10.0;
/// Long enough for a queue that is to go on to be heard.
const SILENCE: Duration = Duration::from_secs(2);

fn status(core: &Core) -> Status {
    core.player.as_ref().unwrap().status()
}

fn until(core: &mut Core, done: impl Fn(&Status) -> bool) -> Status {
    let start = Instant::now();
    loop {
        core.poll();
        let now = status(core);
        if done(&now) {
            return now;
        }
        assert!(start.elapsed() < TIMEOUT, "never: {now:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A core with a song heard from `SECOND_S` on, and the sleep timer set.
fn playing(dir: &Path) -> Core {
    let mut core = Core::scratch(dir, Scratch::Demo);
    core.start();
    let songs = core.library().unwrap().random(1).unwrap();
    let id = songs[0].id.clone();
    core.songs.insert(id.clone(), songs[0].clone());
    core.play_from(&[id], 0, After::Stop, klang_wire::Guests::Never);
    until(&mut core, |now| now.song.is_some() && !now.paused);
    core.with_player(|player| player.seek(SECOND_S));
    core.sleep(klang_wire::SleepKind::After, SLEEP_MIN);
    until(&mut core, |now| {
        now.position_s >= SECOND_S && now.sleep != Rest::Off
    });
    core
}

fn next(dir: &Path, note: Option<Note>) -> Core {
    let mut core = Core::scratch(dir, Scratch::Demo);
    core.take_note(note);
    core.start();
    core
}

#[test]
fn the_next_core_plays_on_with_the_timer() {
    let dir = tempfile::tempdir().unwrap();
    let first = playing(dir.path());
    let song = status(&first).song.unwrap().id;
    let note = first.note();
    drop(first);

    let mut core = next(dir.path(), note);
    let now = until(&mut core, |now| {
        // The song is there first, then its place in it.
        let there = now.song.is_some() && now.position_s > 0.0;
        there && !now.paused && now.sleep != Rest::Off
    });
    drop(core);
    assert_eq!(now.song.unwrap().id, song);
    // Near: a little has played since.
    assert!(now.position_s >= SECOND_S - 1.0, "{}", now.position_s);
    assert!(matches!(now.sleep, Rest::Left(left) if left <= SLEEP_MIN * 60.0));
}

#[test]
fn a_paused_song_leaves_no_note_and_stays_silent() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = playing(dir.path());
    first.with_player(|player| player.pause());
    until(&mut first, |now| now.paused);
    let note = first.note();
    drop(first);
    assert_eq!(note, None);

    let mut core = next(dir.path(), note);
    let start = Instant::now();
    while start.elapsed() < SILENCE {
        core.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
    let now = status(&core);
    drop(core);
    assert!(now.song.is_none() || now.paused, "{now:?}");
}

/// A song heard, as the status tells it.
fn heard(dir: &Path) -> Status {
    let mut core = Core::scratch(dir, Scratch::Demo);
    core.start();
    let song = core.library().unwrap().random(1).unwrap().remove(0);
    Status {
        song: Some(song),
        ..Status::default()
    }
}

/// The status may still show a mode's voice when its window has just left. Nothing follows
/// it if no song of the queue waits.
#[test]
fn a_mode_over_a_finished_queue_leaves_no_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut status = heard(dir.path());
    assert!(note_of(&status).is_some());
    status.scene = true;
    assert_eq!(note_of(&status), None);
}

/// Taken up again it would be loud once more.
#[test]
fn a_song_fading_to_sleep_leaves_no_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut status = heard(dir.path());
    status.sleep = Rest::Left(0.0);
    assert_eq!(note_of(&status), None);
}

/// A station waiting under a mode, as the status says it.
fn waiting() -> OnAir {
    OnAir {
        id: "r".into(),
        origin: Default::default(),
        name: "R".into(),
        cover: None,
        home_page: None,
        state: AirState::Paused,
        title: String::new(),
        song: None,
        why: String::new(),
        tape: None,
    }
}

/// The window leaves the mode, and with it the station is back: the note names it.
#[test]
fn a_station_waiting_under_a_mode_is_noted() {
    let under = Status {
        scene: true,
        ambience: Some("garten".into()),
        air_waits: Some(waiting()),
        ..Status::default()
    };
    let note = note_of(&under).expect("no note");
    assert_eq!(note.on_air.as_deref(), Some("r"));

    // Also under voices of a mode: the station comes, not the queue.
    let voices = Status {
        song: Some(Song::default()),
        ambience: None,
        ..under.clone()
    };
    let note = note_of(&voices).expect("no note");
    assert_eq!(note.on_air.as_deref(), Some("r"));

    // Paused before the mode, or failed: silence.
    let rests = Status {
        rests: true,
        ..under
    };
    assert_eq!(note_of(&rests), None);
}
