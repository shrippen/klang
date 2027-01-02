//! The service's end is played by the test; no real klangd starts.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use cxx_qt_lib::{QByteArray, QGuiApplication, QQmlApplicationEngine, QUrl};
use klang_wire::{Lines, PROTOCOL, Reply, ToService, ToWindow, Update, World, send};

use super::{NEWER_SERVICE, OLDER_SERVICE, Reached, reach};

const TIMEOUT: Duration = Duration::from_secs(30);

/// A fresh folder of one test.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Folder {
        Folder(tempfile::tempdir().unwrap())
    }

    fn socket(&self) -> PathBuf {
        self.0.path().join("k.sock")
    }

    /// A klangd that is a shell script. Another process writes it: a program some test starts
    /// at that moment would inherit our open file, and Linux runs no file open for writing.
    fn script(&self, body: &str) -> PathBuf {
        let path = self.0.path().join("klangd");
        let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod 700 \"$0\"";
        let written = Command::new("sh")
            .args(["-c", write])
            .arg(&path)
            .arg(body)
            .status();
        assert!(written.unwrap().success());
        path
    }

    fn reach(&self) -> std::io::Result<Reached> {
        reach(&self.socket(), &self.0.path().join("klangd"), World::Person)
    }
}

fn welcome(protocol: u32) -> ToWindow {
    ToWindow::Welcome { protocol }
}

/// Greets the next window as a service of `protocol`; what that one says until it goes.
fn greeted(listener: &UnixListener, protocol: u32) -> Vec<ToService> {
    let mut served = accept(listener);
    send(&mut served, &welcome(protocol)).unwrap();
    let mut lines = Lines::new(served.try_clone().unwrap());
    let mut said = Vec::new();
    while let Ok(Some(message)) = lines.read() {
        let ends = message == ToService::MakeWay;
        said.push(message);
        if ends {
            break;
        }
    }
    said
}

/// What the person reads of a window that is not served.
fn trouble(reached: std::io::Result<Reached>) -> Vec<Update> {
    let Ok(Reached::Link(mut link)) = reached else {
        panic!("no window");
    };
    link.poll()
}

/// With a deadline: a window that never comes fails the test instead of holding it.
fn accept(listener: &UnixListener) -> UnixStream {
    listener.set_nonblocking(true).unwrap();
    let until = Instant::now() + TIMEOUT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(TIMEOUT)).unwrap();
                return stream;
            }
            Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(why) => panic!("accept: {why}"),
        }
        assert!(Instant::now() < until, "no window came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_service_that_is_taken_ends_the_window() {
    let folder = Folder::new();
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
    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        drop(accept(&listener));
        let mut served = accept(&listener);
        send(&mut served, &welcome(PROTOCOL)).unwrap();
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

/// Set for the process that shows nothing and hears `KlangApp`.
const HEARING: &str = "KLANG_TROUBLE_HEARD";
const HEARD_TEST: &str = "app::wired::tests::the_same_trouble_told_again_is_heard";
/// Counts the changes of `trouble` and ends with their number.
const LISTENER: &str = "
import QtQuick
import org.shrippen.klang
QtObject {
    id: root
    property int heard: 0
    property KlangApp app: KlangApp { onTroubleChanged: root.heard++ }
    property Timer poll: Timer { interval: 10; repeat: true; running: true; onTriggered: root.app.poll() }
    property Timer end: Timer { interval: 1000; running: true; onTriggered: Qt.exit(root.heard) }
}";

/// The same words told twice are two changes to QML: a closed banner comes back
/// (`app/updates.rs`). Qt in a process of its own, offscreen.
#[test]
fn the_same_trouble_told_again_is_heard() {
    if std::env::var_os(HEARING).is_none() {
        let heard = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", HEARD_TEST, "--nocapture"])
            .env(HEARING, "1")
            .env("QT_QPA_PLATFORM", "offscreen")
            .env("QT_FORCE_STDERR_LOGGING", "1")
            .status()
            .unwrap();
        assert_eq!(heard.code(), Some(2), "changes of `trouble` heard");
        return;
    }

    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        let mut served = accept(&listener);
        send(&mut served, &welcome(PROTOCOL)).unwrap();
        // `KlangApp` asks for the settings as it is made: its first question.
        let reply = Reply::Id(0);
        send(&mut served, &ToWindow::Reply { id: 1, reply }).unwrap();
        for _ in 0..2 {
            let update = Update::Trouble("told".into());
            send(&mut served, &ToWindow::Update(update)).unwrap();
        }
        served
    });
    let Ok(Reached::Link(link)) = folder.reach() else {
        panic!("not served");
    };
    let _served = service.join().unwrap();
    super::MET.set(Some(*link));
    // A QML that does not load would wait for ever.
    std::thread::spawn(|| {
        std::thread::sleep(TIMEOUT);
        std::process::exit(99);
    });

    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load_data(&QByteArray::from(LISTENER), &QUrl::from("qrc:/heard.qml"));
    }
    let code = app.as_mut().map_or(98, |app| app.exec());
    std::process::exit(code);
}

#[test]
fn a_missing_service_is_named() {
    let folder = Folder::new();
    let Err(why) = folder.reach() else {
        panic!("reached something");
    };
    let path = folder.0.path().join("klangd");
    let why = why.to_string();
    assert!(why.contains(path.to_str().unwrap()), "{why}");
}

/// Started while another klangd served, ours gave up; that one then ended with its window.
/// Nobody would serve this window if it did not start one again.
#[test]
fn a_service_that_gave_up_is_started_again() {
    let folder = Folder::new();
    let script = folder.script("echo run >> \"$0.runs\"");
    let runs = script.with_extension("runs");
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
        send(&mut served, &welcome(PROTOCOL)).unwrap();
        Some(served)
    });

    let reached = folder.reach();
    let served = service.join().unwrap();
    let why = reached.as_ref().err();
    assert!(served.is_some(), "not started twice: {why:?}");
    assert!(matches!(reached, Ok(Reached::Link(_))), "not served");
}

#[test]
fn a_service_that_does_not_end_is_named() {
    let folder = Folder::new();
    folder.script("exit 75");
    let Err(why) = folder.reach() else {
        panic!("reached something");
    };
    assert!(why.to_string().contains("still ending"), "{why}");
}

#[test]
fn an_older_service_is_asked_to_make_way() {
    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        let said = greeted(&listener, PROTOCOL - 1);
        let mut served = accept(&listener);
        send(&mut served, &welcome(PROTOCOL)).unwrap();
        (said, served)
    });

    let reached = folder.reach();
    let (said, served) = service.join().unwrap();
    assert_eq!(said, [ToService::MakeWay]);
    let Ok(Reached::Link(mut link)) = reached else {
        panic!("not served");
    };
    assert_eq!(link.poll(), []);
    drop(served);
}

/// A window left over from before must not end the newer player.
#[test]
fn a_newer_service_is_left_alone_and_named() {
    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || greeted(&listener, PROTOCOL + 1));

    let told = trouble(folder.reach());
    assert_eq!(service.join().unwrap(), []);
    assert_eq!(told, [Update::Trouble(NEWER_SERVICE.into())]);
}

/// The klangd beside this window is old itself: asked once, not for ever.
#[test]
fn a_service_that_stays_older_is_named() {
    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        greeted(&listener, PROTOCOL - 1);
        greeted(&listener, PROTOCOL - 1)
    });

    let told = trouble(folder.reach());
    assert_eq!(service.join().unwrap(), []);
    assert_eq!(told, [Update::Trouble(OLDER_SERVICE.into())]);
}

/// A klangd from before protocols greets with a bare word, and does not know `MakeWay`.
#[test]
fn a_service_from_before_protocols_is_named_older() {
    let folder = Folder::new();
    let listener = UnixListener::bind(folder.socket()).unwrap();
    let service = std::thread::spawn(move || {
        for _ in 0..2 {
            let mut served = accept(&listener);
            served.write_all(b"\"Welcome\"\n").unwrap();
            let mut said = String::new();
            let _ = BufReader::new(served).read_line(&mut said);
        }
    });

    let told = trouble(folder.reach());
    service.join().unwrap();
    assert_eq!(told, [Update::Trouble(OLDER_SERVICE.into())]);
}

/// The wait is for the end, not for the next word.
#[test]
fn a_service_that_talks_on_is_not_waited_for_for_ever() {
    let (window, mut served) = UnixStream::pair().unwrap();
    let service = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && served.write_all(b"\"Taken\"\n").is_ok() {
            std::thread::sleep(Duration::from_millis(50));
        }
    });

    let start = Instant::now();
    let ended = super::make_way(window, Duration::from_millis(300));
    let took = start.elapsed();
    service.join().unwrap();

    assert!(ended.is_err(), "taken for ended");
    assert!(took < Duration::from_secs(2), "{took:?}");
}

/// A package with demo code is told by this line.
#[cfg(feature = "demo")]
#[test]
fn the_package_check_looks_for_the_demo_line() {
    let check = include_str!("../../../../../scripts/check-package.sh");
    assert!(
        check.contains(super::DEMO_BUILD),
        "check-package.sh does not look for the line"
    );
}
