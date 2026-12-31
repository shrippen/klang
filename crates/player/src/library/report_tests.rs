//! Playback reports against a server that takes them, one that does not, and one that fails.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use klang_navidrome::{PlayState, Playback, Scrobble};

use super::Library;
use crate::Settings;
use crate::core::{Outcome, Unsent};
use crate::source::Servers;

const LISTED: &str = r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"playbackReport","versions":[1]}]}}"#;
const PLAIN: &str = r#"{"subsonic-response":{"status":"ok"}}"#;

/// Reads one request and answers it: the extensions with `status` and `body`.
fn answer(mut socket: TcpStream, asked: &Mutex<Vec<String>>, status: u16, body: &str) {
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = format!("http://{}", listener.local_addr().unwrap());
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = asked.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            answer(socket, &seen, status, body);
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let servers = Servers::open(&settings).unwrap();
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(servers)), dir.path(), u64::MAX, history).unwrap();

    (library, asked, dir)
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

/// The sender logs it and tries again.
#[test]
fn a_server_that_does_not_say_is_a_failure() {
    let (library, asked, _dir) = library(500, "");
    assert!(library.report_playback(&playback(), "desk").is_err());
    library.scrobble("a", Scrobble::NowPlaying).unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 1);
}
