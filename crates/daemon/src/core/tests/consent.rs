//! The yes to a readable sign-in, taken back or given while a load waits or runs: the
//! password goes by what the settings say when it is sent.
//!
//! The server here answers over http; `hold` keeps back the next answer of Navidrome's own
//! way and then refuses the token, so that klang has to sign in anew.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);
const PLAYS: &str = "navidrome.plain-login-plays";
const RULES: &str = "navidrome.plain-login";
const SIGN_IN: &str = "POST /auth/login";
const SMART: &str =
    r#"{"name":"Folk","rules":{"all":[{"is":{"genre":"Folk"}}]},"path":"","sync":false}"#;

type Hold = Arc<Mutex<Option<(Sender<()>, Receiver<()>)>>>;

#[derive(Clone, Default)]
struct Server {
    url: String,
    asked: Arc<Mutex<Vec<String>>>,
    hold: Hold,
}

impl Server {
    fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server {
            url: format!("http://{}", listener.local_addr().unwrap()),
            ..Server::default()
        };
        let answering = server.clone();
        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let server = answering.clone();
                std::thread::spawn(move || server.answer(socket));
            }
        });
        server
    }

    fn answer(&self, mut socket: TcpStream) {
        let mut reader = BufReader::new(socket.try_clone().unwrap());
        let (mut asked, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if asked.is_empty() {
                let mut words = line.split(' ');
                let method = words.next().unwrap_or_default();
                asked = format!("{method} {}", words.next().unwrap_or_default());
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
        self.asked.lock().unwrap().push(asked.clone());

        let (status, body) = self.reply(&asked);
        let reply = format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = socket.write_all(reply.as_bytes());
    }

    fn reply(&self, asked: &str) -> (u16, &'static str) {
        if asked.contains(" /api/") {
            let held = self.hold.lock().unwrap().take();
            if let Some((reached, release)) = held {
                reached.send(()).unwrap();
                let _ = release.recv_timeout(PATIENCE);
                return (401, "");
            }
        }
        match asked {
            SIGN_IN => (200, r#"{"token":"t"}"#),
            _ if asked.contains("/auth/login") => (405, ""),
            _ if asked.contains("/api/scrobble") => (200, "[]"),
            _ if asked.contains("/api/playlist") => (200, SMART),
            _ => (200, r#"{"subsonic-response":{"status":"ok"}}"#),
        }
    }

    /// Holds the next answer: (says when it is asked, lets it go).
    fn hold(&self) -> (Receiver<()>, Sender<()>) {
        let (reached, asked) = channel();
        let (release, released) = channel();
        *self.hold.lock().unwrap() = Some((reached, released));
        (asked, release)
    }

    fn sign_ins(&self) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|line| *line == SIGN_IN).count()
    }
}

/// A core over `server`, its account set and `yes` given for it.
fn over(server: &Server, yes: Option<&str>) -> (tempfile::TempDir, Core) {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    let mut settings = core.settings.get();
    settings.navidrome.url.clone_from(&server.url);
    settings.navidrome.user = "ada".into();
    settings.navidrome.password = "hunter2".into();
    core.settings.set(settings);
    if let Some(yes) = yes {
        say(&mut core, yes, &server.url);
    }
    (dir, core)
}

fn say(core: &mut Core, key: &str, url: &str) {
    core.set_setting(key, &json!(url).to_string()).unwrap();
}

fn checks(navidrome: Check) -> Checks {
    Checks {
        navidrome,
        audiomuse: Check::Off,
    }
}

const AWAY: Check = Check::Failed(connect::Problem::Unreachable);

/// Polls until `count` loads reported.
fn reported(core: &mut Core, count: usize) {
    let start = Instant::now();
    let mut updates = Vec::new();
    while reports(&updates).len() < count && start.elapsed() < PATIENCE {
        updates.extend(core.poll());
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(reports(&updates).len(), count);
}

fn looking_back(core: &mut Core) {
    core.load_heard(0, 100, 0);
}

fn rules(core: &mut Core) {
    core.load_rules(Some("p1".into()));
}

/// A load waits for the server; the yes is taken back before the server answers.
#[test]
fn a_waiting_load_heeds_a_yes_taken_back() {
    for (key, load) in [
        (PLAYS, looking_back as fn(&mut Core)),
        (RULES, rules as fn(&mut Core)),
    ] {
        let server = Server::start();
        let (_dir, mut core) = over(&server, Some(key));
        core.checked(checks(AWAY));
        load(&mut core);
        reported(&mut core, 1);

        say(&mut core, key, "");
        core.checked(checks(Check::Ok));
        reported(&mut core, 1);

        assert_eq!(server.sign_ins(), 0, "{key}");
    }
}

/// The yes is taken back while a load runs, and the server then refuses the token.
#[test]
fn a_running_load_does_not_sign_in_after_a_yes_taken_back() {
    for (key, load) in [
        (PLAYS, looking_back as fn(&mut Core)),
        (RULES, rules as fn(&mut Core)),
    ] {
        let server = Server::start();
        let (_dir, mut core) = over(&server, Some(key));
        core.checked(checks(Check::Ok));
        let (reached, release) = server.hold();
        load(&mut core);
        reached.recv_timeout(PATIENCE).unwrap();

        say(&mut core, key, "");
        release.send(()).unwrap();
        reported(&mut core, 1);

        assert_eq!(server.sign_ins(), 1, "{key}");
    }
}

/// The yes given while a load waits counts for it.
#[test]
fn a_waiting_load_heeds_a_yes_given() {
    let server = Server::start();
    let (_dir, mut core) = over(&server, None);
    core.checked(checks(AWAY));
    looking_back(&mut core);
    reported(&mut core, 1);

    say(&mut core, PLAYS, &server.url);
    core.checked(checks(Check::Ok));
    reported(&mut core, 1);

    assert_eq!(server.sign_ins(), 1);
}
