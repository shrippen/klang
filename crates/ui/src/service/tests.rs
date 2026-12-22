use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use klang_wire::{Command, Json, Lines, Property, Query, Reply, ToService, ToWindow, send};

use super::{serve, translate};
use crate::core::{Core, Scratch, Update};
use crate::outbox::Outbox;

const TIMEOUT: Duration = Duration::from_secs(30);

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("klang-service-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn served(dir: &Path) -> (UnixStream, std::thread::JoinHandle<()>) {
    let (window, theirs) = UnixStream::pair().unwrap();
    let dir = dir.to_path_buf();
    let service = serve(theirs, move || Core::scratch(&dir, Scratch::Servers)).unwrap();
    (window, service)
}

/// A window that reads nothing: replies pile up far beyond the socket's buffer, the loop
/// goes on, and afterwards every one of them is there, in order.
#[test]
fn a_window_that_stops_reading_does_not_stop_the_loop() {
    const ASKS: u32 = 2000;
    let dir = temp_dir("stalled");
    let file = dir.join("settings.yaml");
    let (mut window, service) = served(&dir);
    for id in 1..=ASKS {
        let query = Query::Settings;
        send(&mut window, &ToService::Ask { id, query }).unwrap();
    }
    let change = Command::SetSetting {
        key: "output.volume".into(),
        value: "0.25".into(),
    };
    send(&mut window, &ToService::Do(change)).unwrap();

    let start = Instant::now();
    while !file.exists() && start.elapsed() < TIMEOUT {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(file.exists(), "the loop waits for the window");

    window.set_read_timeout(Some(TIMEOUT)).unwrap();
    let mut lines = Lines::new(window.try_clone().unwrap());
    let mut replies = Vec::new();
    loop {
        match lines.read::<ToWindow>().unwrap().unwrap() {
            ToWindow::Reply {
                id,
                reply: Reply::Json(_),
            } => replies.push(id),
            // The answer to the last command.
            ToWindow::Update(klang_wire::Update::Trouble(why)) if why.is_empty() => break,
            _ => {}
        }
    }
    window.shutdown(std::net::Shutdown::Both).unwrap();
    window_gone(service);
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(replies, (1..=ASKS).collect::<Vec<_>>());
}

fn window_gone(service: std::thread::JoinHandle<()>) {
    let start = Instant::now();
    while !service.is_finished() && start.elapsed() < TIMEOUT {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(service.is_finished(), "the service outlives its stream");
    service.join().unwrap();
}

/// The lines of the window's end are all closed: the service ends, also while its writer
/// still has something to say.
#[test]
fn the_end_of_the_stream_ends_the_service() {
    let dir = temp_dir("gone");
    let (mut window, service) = served(&dir);
    send(&mut window, &ToService::Do(Command::Start)).unwrap();
    window.shutdown(std::net::Shutdown::Both).unwrap();
    window_gone(service);
    let _ = std::fs::remove_dir_all(dir);
}

/// Levels left out on the way lose no beat: each carries all beats so far.
#[test]
fn no_beat_is_lost() {
    let dir = temp_dir("beats");
    let core = Core::scratch(&dir, Scratch::Servers);
    let (mut total, mut outbox) = (0, Outbox::default());
    for beats in [1, 0, 2, 1] {
        let levels = Update::Levels {
            level: f64::from(beats),
            low: 0.0,
            mid: 0.0,
            high: 0.0,
            beats,
            spectrum: "[]".into(),
        };
        for told in translate(&core, levels, &mut total) {
            outbox.push(ToWindow::Update(told));
        }
    }
    let _ = std::fs::remove_dir_all(dir);

    let Some(ToWindow::Update(klang_wire::Update::Levels(levels))) = outbox.pop() else {
        panic!("no levels");
    };
    assert_eq!((levels.beats, levels.level), (4, 1.0));
    assert_eq!(levels.spectrum, Json::new("[]".into()));
    assert!(outbox.pop().is_none(), "older levels were kept");
}

/// The ids put aside come with the albums and when the player opens.
#[test]
fn the_ids_put_aside_follow_the_player() {
    let dir = temp_dir("later");
    let core = Core::scratch(&dir, Scratch::Servers);
    let ready = Update::Ready {
        ready: true,
        muse: false,
    };
    let told = translate(&core, ready, &mut 0);
    let _ = std::fs::remove_dir_all(dir);
    let ids = klang_wire::Update::Set {
        property: Property::Page(klang_wire::Page::LaterIds),
        value: Json::new("[]".into()),
    };
    assert_eq!(told.get(1), Some(&ids));
}

/// An older list may still wait in the window: a fresh one goes out before the window's own
/// question is answered, so the older cannot come back over it.
#[test]
fn an_album_put_aside_is_told_before_the_next_reply() {
    let dir = temp_dir("aside");
    let (mut window, service) = served(&dir);
    let note = Command::NoteLater { id: "a".into() };
    send(&mut window, &ToService::Do(note)).unwrap();
    let query = Query::LaterIds;
    send(&mut window, &ToService::Ask { id: 1, query }).unwrap();

    let mut lines = Lines::new(window.try_clone().unwrap());
    let mut told = false;
    while let Some(message) = lines.read::<ToWindow>().unwrap() {
        match message {
            ToWindow::Reply { .. } => break,
            ToWindow::Update(klang_wire::Update::Set { property, .. }) => {
                told |= property == Property::Page(klang_wire::Page::LaterIds);
            }
            ToWindow::Update(_) => {}
        }
    }
    drop((lines, window));
    let _ = service.join();
    let _ = std::fs::remove_dir_all(dir);
    assert!(told, "only the reply");
}
