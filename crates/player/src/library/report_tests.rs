//! Playback reports against a server that takes them, one that does not, and one that fails.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use klang_navidrome::{PlayState, Playback, Scrobble};

use super::Library;
use crate::core::{Outbox, Outcome, Sent, Unsent};
use crate::source::Servers;
use crate::{Settings, SettingsCell};

const LISTED: &str = r#"{"subsonic-response":{"status":"ok","openSubsonicExtensions":[{"name":"playbackReport","versions":[1]}]}}"#;
const PLAIN: &str = r#"{"subsonic-response":{"status":"ok"}}"#;

const MAYBE: Sent = Sent::Maybe { failed: 0 };
const TOKEN: &str = r#"{"token":"t"}"#;

/// Status and body for the request of a path.
pub(crate) type Replies = Arc<dyn Fn(&str) -> (u16, &'static str) + Send + Sync>;

/// Reads one request and answers it as `replies` says.
fn answer(mut socket: TcpStream, asked: &Mutex<Vec<String>>, replies: &Replies) {
    let mut reader = BufReader::new(socket.try_clone().unwrap());
    let (mut method, mut path, mut length) = (String::new(), String::new(), 0);
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if path.is_empty() {
            let mut words = line.split(' ');
            method = words.next().unwrap_or_default().to_string();
            path = words.next().unwrap_or_default().to_string();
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

    asked.lock().unwrap().push(format!("{method} {path}"));
    let (status, body) = replies(&path);
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(reply.as_bytes());
}

/// A library on a server that answers as `replies` says, the calls it got, its address.
/// The yes to read the plays at `url`.
fn said_yes(library: &Library, url: &str) {
    let mut settings = Settings::default();
    settings.navidrome.plain_login_plays = url.to_string();
    library.follow_consent(&SettingsCell::new(settings));
}

pub(crate) fn fake(
    replies: Replies,
) -> (Library, Arc<Mutex<Vec<String>>>, String, tempfile::TempDir) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut settings = Settings::default();
    settings.navidrome.url = format!("http://{}", listener.local_addr().unwrap());
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = asked.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let (seen, replies) = (seen.clone(), replies.clone());
            std::thread::spawn(move || answer(socket, &seen, &replies));
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let servers = Servers::open(&settings).unwrap();
    let history = dir.path().join("history.yaml");
    let library = Library::with(Ok(Arc::new(servers)), dir.path(), u64::MAX, history).unwrap();

    (library, asked, settings.navidrome.url, dir)
}

/// A library on such a server: the extensions with `status` and `body`; the calls it got.
fn library(
    status: u16,
    body: &'static str,
) -> (Library, Arc<Mutex<Vec<String>>>, tempfile::TempDir) {
    let (library, asked, _, dir) = serve(status, body, "[]");

    (library, asked, dir)
}

/// As `library`, Navidrome's own list of plays being `listed`, and its address.
fn serve(
    status: u16,
    body: &'static str,
    listed: &'static str,
) -> (Library, Arc<Mutex<Vec<String>>>, String, tempfile::TempDir) {
    fake(Arc::new(move |path: &str| {
        if path.ends_with("getOpenSubsonicExtensions") {
            return (status, body);
        }
        if path.starts_with("/auth/") {
            return (200, TOKEN);
        }
        match path.starts_with("/api/scrobble") {
            true => (200, listed),
            false => (200, PLAIN),
        }
    }))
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
    let play = |sent| Unsent {
        song_id: "a".into(),
        sent,
        ..Unsent::default()
    };

    assert_eq!(library.tell(&play(MAYBE)), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 0);
    assert_eq!(library.tell(&play(Sent::Never)), Outcome::Done);
    assert_eq!(calls(&asked, "/scrobble"), 1);
}

/// An empty list may mean that the server keeps none: it is no proof.
#[test]
fn an_empty_list_of_plays_proves_nothing() {
    let (library, asked, url, _dir) = serve(200, PLAIN, "[]");
    said_yes(&library, &url);
    let play = Unsent {
        song_id: "a".into(),
        at: 100,
        sent: MAYBE,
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
    said_yes(&library, &url);
    let play = Unsent {
        song_id: "a".into(),
        at: 100,
        sent: MAYBE,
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

    assert_eq!(outbox.next(now).unwrap().sent, Sent::Never);
}

/// `/rest` answers, Navidrome's own way as `own` says.
fn walled(own: (u16, &'static str)) -> Replies {
    Arc::new(
        move |path: &str| match path.starts_with("/api/") || path.starts_with("/auth/") {
            true => own,
            false => (200, PLAIN),
        },
    )
}

/// An outbox whose first play, `lost`, left without an answer.
fn with_lost_play(library: &Library) -> Outbox {
    let mut outbox = Outbox::new(library.account().unwrap(), Vec::new());
    let now = Instant::now();
    outbox.add("lost".into(), 100);
    outbox.next(now).unwrap();
    outbox.done(Outcome::Away, now);
    outbox.heard();

    outbox
}

/// Tells all that is due at `now`.
fn deliver(library: &Library, outbox: &mut Outbox, now: Instant) {
    for _ in 0..100 {
        let Some(play) = outbox.next(now) else {
            return;
        };
        outbox.done(library.tell(&play), now);
    }
}

/// A proxy that lets only `/rest` through, or signs in on its own.
#[test]
fn a_play_that_cannot_be_looked_up_holds_up_no_other() {
    let html = (200, "<html></html>");
    for own in [(401, ""), (403, ""), (405, ""), (302, ""), html] {
        let (library, asked, url, _dir) = fake(walled(own));
        said_yes(&library, &url);
        let mut outbox = with_lost_play(&library);
        for n in 0..10 {
            outbox.add(format!("s{n}"), 200 + n);
        }

        deliver(&library, &mut outbox, Instant::now());

        assert_eq!(calls(&asked, "/scrobble"), 10, "{own:?}");
    }
}

/// Each play told is a sign of the server, not a reason to sign in again.
#[test]
fn a_refused_look_up_is_not_repeated_at_each_answer() {
    let (library, asked, url, _dir) = fake(walled((401, "")));
    said_yes(&library, &url);
    let mut outbox = with_lost_play(&library);
    let now = Instant::now();
    deliver(&library, &mut outbox, now);
    let signed_in = calls(&asked, "/auth/login");

    for n in 0..5 {
        outbox.add(format!("s{n}"), 200 + n);
        outbox.heard();
        deliver(&library, &mut outbox, now);
    }

    assert_eq!(calls(&asked, "/auth/login"), signed_in);
}

/// Some proxies answer 404 while the server behind them is down.
#[test]
fn a_404_for_everything_drops_nothing() {
    let (library, _, url, _dir) = fake(Arc::new(|_: &str| (404, "")));
    for yes in [false, true] {
        if yes {
            said_yes(&library, &url);
        }
        let mut outbox = with_lost_play(&library);
        outbox.add("b".into(), 200);
        outbox.add("c".into(), 300);

        let mut now = Instant::now();
        for _ in 0..50 {
            deliver(&library, &mut outbox, now);
            now += Duration::from_secs(60 * 60);
        }

        assert_eq!(outbox.plays().len(), 3, "signed in: {yes}");
    }
}

/// Navidrome before 0.64 answers over `/rest` and has no list; an unknown song is code 70.
#[test]
fn what_cannot_be_told_or_is_unknown_leaves_the_list() {
    let (library, _, url, _dir) = fake(walled((404, "")));
    said_yes(&library, &url);
    let mut outbox = with_lost_play(&library);
    deliver(&library, &mut outbox, Instant::now());
    assert_eq!(outbox.plays().len(), 0);

    let gone = r#"{"subsonic-response":{"status":"failed","error":{"code":70,"message":"no"}}}"#;
    let (library, ..) = fake(Arc::new(move |_: &str| (200, gone)));
    let mut outbox = Outbox::new(library.account().unwrap(), Vec::new());
    outbox.add("a".into(), 100);
    deliver(&library, &mut outbox, Instant::now());
    assert_eq!(outbox.plays().len(), 0);
}

/// The sender logs it and tries again.
#[test]
fn a_server_that_does_not_say_is_a_failure() {
    let (library, asked, _dir) = library(500, "");
    assert!(library.report_playback(&playback(), "desk").is_err());
    library.scrobble("a", Scrobble::NowPlaying).unwrap();
    assert_eq!(calls(&asked, "/scrobble"), 1);
}

/// klang 0.1 asked the yes for the rules only: no way that reads the plays signs in with
/// it, nor reads them with the token the rules brought.
#[test]
fn the_yes_of_0_1_signs_in_for_the_rules_only() {
    let (library, asked, url, _dir) = serve(200, PLAIN, "[]");
    let mut settings = Settings::default();
    settings.navidrome.plain_login = url;
    library.follow_consent(&SettingsCell::new(settings));
    let listed = || {
        let asked = asked.lock().unwrap();
        asked
            .iter()
            .filter(|line| line.contains("/api/scrobble"))
            .count()
    };
    let read = || {
        let _ = library.diary(&[(0, 100)], &|| true);
        let _ = library.look_back(0, 100, 0, &|| true);
        let _ = library.on_days(&[(0, 100)], 3, &|| true);
        // Echolot, Bohrkern and Flur.
        let _ = library.heard(&[], &|| true);
        let mut outbox = with_lost_play(&library);
        deliver(&library, &mut outbox, Instant::now());
    };

    read();
    assert_eq!(calls(&asked, "POST /auth/login"), 0);

    assert_eq!(library.rules_page(None).unwrap().plain, None);
    assert_eq!(calls(&asked, "POST /auth/login"), 1);
    read();
    assert_eq!(listed(), 0);
}
