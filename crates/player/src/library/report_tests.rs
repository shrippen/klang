//! Playback reports against a server that takes them, one that does not, and one that fails.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use klang_navidrome::{PlayState, Playback, Scrobble};

use super::Library;
use crate::Settings;
use crate::core::{Outbox, Outcome, Unsent};
use crate::source::Servers;

const LISTED: &str = r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"playbackReport","versions":[1]}]}}"#;
const PLAIN: &str = r#"{"subsonic-response":{"status":"ok"}}"#;

const TOKEN: &str = r#"{"token":"t"}"#;

/// Reads one request and answers it: the extensions with `status` and `body`, Navidrome's
/// own list of plays with `listed`.
fn answer(
    mut socket: TcpStream,
    asked: &Mutex<Vec<String>>,
    status: u16,
    body: &str,
    listed: &str,
) {
    let mut reader = BufReader::new(socket.try_clone().unwrap());
    let (mut path, mut length) = (String::new(), 0);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if path.is_empty() {
            path = line.split(' ').nth(1).unwrap_or_default().to_string();
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
        if line == "\r\n" {
            break;
        }
    }
    reader.read_exact(&mut vec![0; length]).unwrap();

    let extensions = path.ends_with("getOpenSubsonicExtensions");
    let (status, body) = match extensions {
        true => (status, body),
        false if path.starts_with("/auth/") => (200, TOKEN),
        false if path.starts_with("/api/scrobble") => (200, listed),
        false => (200, PLAIN),
    };
    asked.lock().unwrap().push(path);
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(reply.as_bytes());
}

/// A library on such a server, and the calls it got.
fn library(
    status: u16,
    body: &'static str,
) -> (Library, Arc<Mutex<Vec<String>>>, tempfile::TempDir) {
    let (library, asked, _, dir) = serve(status, body, "[]");

    (library, asked, dir)
}

/// As `library`, the server's list of plays being `listed`, and its address.
fn serve(
    status: u16,
    body: &'static str,
    listed: &'static str,
) -> (Library, Arc<Mutex<Vec<String>>>, String, tempfile::TempDir) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = format!("http://{}", listener.local_addr().unwrap());
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = asked.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            answer(socket, &seen, status, body, listed);
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let servers = Servers::open(&settings).unwrap();
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(servers)), dir.path(), u64::MAX, history).unwrap();

    (library, asked, settings.navidrome.url, dir)
}

fn calls(asked: &Mutex<Vec<String>>, name: &str) -> usize {
    let asked = asked.lock().unwrap();
    asked.iter().filter(|path| path.ends_with(name)).count()
}

fn playback() -> Playback {
    Playback {
        id: "a".into(),
        state: PlayState::Playing,
        position_s: 0.0,
        rate: 1.0,
    }
}

#[test]
fn reports_take_the_place_of_now_playing() {
    let (library, asked, _dir) = library(200, LISTED);
    library.scrobble("a", Scrobble::NowPlaying).unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 0);
    library.report_playback(&playback(), "desk").unwrap();
    assert_eq!(calls(&asked, "/reportPlayback"), 1);
    // The play still counts.
    library.scrobble("a", Scrobble::Played).unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 1);
}

#[test]
fn a_server_without_reports_is_told_now_playing() {
    let (library, asked, _dir) = library(200, PLAIN);
    library.scrobble("a", Scrobble::NowPlaying).unwrap();
    library.report_playback(&playback(), "desk").unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 1);
    assert_eq!(calls(&asked, "/reportPlayback"), 0);
}

/// Over http without a yes the server's list cannot be read.
#[test]
fn a_play_that_cannot_be_looked_up_is_not_sent_twice() {
    let (library, asked, _dir) = library(200, PLAIN);
    let play = |tried| Unsent {
        song_id: "a".into(),
        tried,
        ..Unsent::default()
    };

    assert_eq!(library.tell(&play(true)), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 0);
    assert_eq!(library.tell(&play(false)), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 1);
}

/// An empty list may mean that the server keeps none: it is no proof.
#[test]
fn an_empty_list_of_plays_proves_nothing() {
    let (library, asked, url, _dir) = serve(200, PLAIN, "[]");
    library.allow_plain_login(&url);
    let play = Unsent {
        song_id: "a".into(),
        at: 100,
        tried: true,
        ..Unsent::default()
    };

    assert_eq!(library.tell(&play), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 0);
}

/// Other plays listed, this one not: it did not arrive.
#[test]
fn a_play_missing_from_a_list_with_plays_is_sent() {
    let other = r#"[{"mediaFileId":"b","submissionTime":50}]"#;
    let (library, asked, url, _dir) = serve(200, PLAIN, other);
    library.allow_plain_login(&url);
    let play = Unsent {
        song_id: "a".into(),
        at: 100,
        tried: true,
        ..Unsent::default()
    };

    assert_eq!(library.tell(&play), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 1);
}

/// Nothing listened: the play did not arrive, and no list need say so.
#[test]
fn a_try_that_never_reached_the_server_stays_untried() {
    // Nothing listens on port 1.
    let mut settings = Settings::default();
    settings.navidrome.url = "http://127.0.0.1:1".into();
    let dir = tempfile::tempdir().unwrap();
    let servers = Servers::open(&settings).unwrap();
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(servers)), dir.path(), u64::MAX, history).unwrap();
    let mut outbox = Outbox::new(library.account().unwrap(), Vec::new());
    outbox.add("a".into(), 100);
    let now = Instant::now();

    let play = outbox.next(now).unwrap();
    outbox.done(library.tell(&play), now);
    outbox.heard();

    assert!(!outbox.next(now).unwrap().tried);
}

/// The sender logs it and tries again.
#[test]
fn a_server_that_does_not_say_is_a_failure() {
    let (library, asked, _dir) = library(500, "");
    assert!(library.report_playback(&playback(), "desk").is_err());
    library.scrobble("a", Scrobble::NowPlaying).unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 1);
}
