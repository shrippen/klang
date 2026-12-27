use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use klang_wire::{Command, Lines, Property, Query, Reply, ToService, ToWindow, send};
#[cfg(feature = "demo")]
use klang_wire::{Load, Shelves};

use super::serve;
use crate::core::{Core, Scratch};

mod attach;
#[cfg(feature = "demo")]
mod loads;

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
    let service = serve(move || Core::scratch(&dir, Scratch::Servers), |_| {}).unwrap();
    service.attach(theirs).unwrap();
    (window, service.close())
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
            ToWindow::Update(_) | ToWindow::Welcome | ToWindow::Taken => {}
        }
    }
    drop((lines, window));
    let _ = service.join();
    let _ = std::fs::remove_dir_all(dir);
    assert!(told, "only the reply");
}

/// What a window reads until a message that `last` picks, each update by its name.
#[cfg(feature = "demo")]
fn read_until(lines: &mut Lines<UnixStream>, last: &str) -> Vec<String> {
    let mut names = Vec::new();
    while names.last().map(String::as_str) != Some(last) {
        let message = lines.read::<ToWindow>().unwrap().expect("the stream ended");
        let name = match message {
            ToWindow::Update(klang_wire::Update::Set { property, .. }) => format!("{property:?}"),
            ToWindow::Update(klang_wire::Update::Ready { .. }) => "Ready".into(),
            ToWindow::Update(klang_wire::Update::Loaded { kind, .. }) => format!("{kind:?}"),
            _ => continue,
        };
        names.push(name);
    }
    names
}

/// The ids put aside follow `ready` and the albums at once, and both come before the report.
#[cfg(feature = "demo")]
#[test]
fn the_ids_put_aside_come_right_after_what_they_belong_to() {
    let dir = temp_dir("order");
    let (mut window, theirs) = UnixStream::pair().unwrap();
    let scratch = dir.clone();
    let service = serve(move || Core::scratch(&scratch, Scratch::Demo), |_| {}).unwrap();
    service.attach(theirs).unwrap();
    let service = service.close();
    window.set_read_timeout(Some(TIMEOUT)).unwrap();
    let mut lines = Lines::new(window.try_clone().unwrap());
    send(&mut window, &ToService::Do(Command::Start)).unwrap();
    let mut started = read_until(&mut lines, "Ready");
    started.extend(read_until(&mut lines, "Page(LaterIds)"));

    let query = Query::Load(Load::Albums(Shelves::Later));
    send(&mut window, &ToService::Ask { id: 1, query }).unwrap();
    let loaded = read_until(&mut lines, "Later");

    drop((lines, window));
    let _ = service.join();
    let _ = std::fs::remove_dir_all(dir);

    let ready = started.iter().position(|name| name == "Ready").unwrap();
    assert_eq!(started[ready..], ["Ready", "Page(LaterIds)"]);
    let page = loaded
        .iter()
        .position(|name| name == "Page(Later)")
        .unwrap();
    assert_eq!(loaded[page..], ["Page(Later)", "Page(LaterIds)", "Later"]);
}
