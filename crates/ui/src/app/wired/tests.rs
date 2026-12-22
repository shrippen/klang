//! The service's end is played by the test; no real klangd starts.

use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use klang_wire::{ToWindow, Update, World, send};

use super::{Reached, reach};

const TIMEOUT: Duration = Duration::from_secs(30);

/// A fresh folder of one test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("klang-met-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("k.sock")
    }

    fn reach(&self) -> std::io::Result<Reached> {
        reach(&self.socket(), &self.0.join("klangd"), World::Person)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn accept(listener: &UnixListener) -> UnixStream {
    listener.accept().unwrap().0
}

#[test]
fn a_service_that_is_taken_ends_the_window() {
    let folder = Folder::new("taken");
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        send(&mut accept(&listener), &ToWindow::Taken).unwrap();
    });
    let reached = folder.reach().unwrap();
    service.join().unwrap();
    assert!(matches!(reached, Reached::Taken), "not told apart");
}

/// A klangd on its way out: its stream ends without a word, and the next one serves.
#[test]
fn the_end_before_the_welcome_is_tried_again() {
    let folder = Folder::new("again");
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        drop(accept(&listener));
        let mut served = accept(&listener);
        send(&mut served, &ToWindow::Welcome).unwrap();
        // In the same breath: it must not be lost with the greeting.
        let update = Update::Trouble("told".into());
        send(&mut served, &ToWindow::Update(update)).unwrap();
        served
    });

    let Ok(Reached::Link(mut link)) = folder.reach() else {
        panic!("not served");
    };
    let served = service.join().unwrap();
    let start = Instant::now();
    let mut told = Vec::new();
    while told.is_empty() && start.elapsed() < TIMEOUT {
        told = link.poll();
    }
    drop(served);
    assert_eq!(told, [Update::Trouble("told".into())]);
}

#[test]
fn a_missing_service_is_named() {
    let folder = Folder::new("missing");
    let Err(why) = folder.reach() else {
        panic!("reached something");
    };
    let path = folder.0.join("klangd");
    let why = why.to_string();
    assert!(why.contains(path.to_str().unwrap()), "{why}");
}

/// Started while another klangd served, ours gave up; that one then ended with its window.
/// Nobody would serve this window if it did not start one again.
#[test]
fn a_service_that_gave_up_is_started_again() {
    let folder = Folder::new("gave-up");
    let (script, runs) = (folder.0.join("klangd"), folder.0.join("klangd.runs"));
    std::fs::write(&script, "#!/bin/sh\necho run >> \"$0.runs\"\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let socket = folder.socket();
    let service = std::thread::spawn(move || {
        let start = Instant::now();
        let twice = || std::fs::read_to_string(&runs).is_ok_and(|runs| runs.lines().count() > 1);
        while !twice() {
            if start.elapsed() > Duration::from_secs(5) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut served = accept(&UnixListener::bind(socket).unwrap());
        send(&mut served, &ToWindow::Welcome).unwrap();
        Some(served)
    });

    let reached = folder.reach();
    let served = service.join().unwrap();
    assert!(served.is_some(), "started only once");
    assert!(matches!(reached, Ok(Reached::Link(_))), "not served");
}

#[test]
fn a_service_that_does_not_end_is_named() {
    let folder = Folder::new("busy");
    let script = folder.0.join("klangd");
    std::fs::write(&script, "#!/bin/sh\nexit 75\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
    let Err(why) = folder.reach() else {
        panic!("reached something");
    };
    assert!(why.to_string().contains("still ending"), "{why}");
}
