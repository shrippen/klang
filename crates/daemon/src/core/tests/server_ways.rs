//! Whether Navidrome finds ways itself: asked after the checks, which never wait for it.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};

use super::*;
use klang_wire::{Live, Property};

const LISTED: &str = r#"{"subsonic-response":{"status":"ok",
    "openSubsonicExtensions":[{"name":"sonicSimilarity","versions":[1]}]}}"#;
const OK: &str = r#"{"subsonic-response":{"status":"ok"}}"#;
/// Well under the time a call may take.
const PROMPTLY: Duration = Duration::from_secs(5);

/// A Navidrome on this machine that holds its extensions back until `release` is sent to.
fn holding(release: Receiver<()>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());

    std::thread::spawn(move || {
        let mut release = Some(release);
        for mut socket in listener.incoming().flatten() {
            let mut asked = [0; 4096];
            let read = socket.read(&mut asked).unwrap();
            let extensions = String::from_utf8_lossy(&asked[..read]).contains("Extensions");
            let held = extensions.then(|| release.take()).flatten();

            std::thread::spawn(move || {
                let body = match held {
                    Some(held) => {
                        let _ = held.recv();
                        LISTED
                    }
                    None => OK,
                };
                let reply = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(reply.as_bytes());
            });
        }
    });

    address
}

/// Polls until an update says `wanted`, at most `PROMPTLY`.
fn told(core: &mut Core, wanted: impl Fn(&Update) -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < PROMPTLY {
        if core.poll().iter().any(&wanted) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    false
}

fn says_server_ways(update: &Update) -> bool {
    let json = value_of(update, Property::Player(Live::Connection));
    json.is_some_and(|json| serde_json::from_str::<Value>(json).unwrap()["serverWays"] == true)
}

#[test]
fn a_hanging_extensions_call_does_not_hold_up_the_player() {
    let (release, held) = channel();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let settings = format!("navidrome: {{url: \"{}\", password: pw}}\n", holding(held));
    std::fs::write(&file, settings).unwrap();
    let mut core = Core::at(file, KeyStore::Memory);

    core.connect();
    let ready = |update: &Update| matches!(update, Update::Ready { ready: true, .. });
    assert!(
        told(&mut core, ready),
        "the player waits for the extensions"
    );

    release.send(()).unwrap();
    assert!(told(&mut core, says_server_ways), "the ways are never told");
}

/// A Navidrome elsewhere in the network, over http: the check calls it readable, and it
/// finds ways all the same. `0.0.0.0` reaches this machine and does not count as it.
#[test]
fn a_server_over_http_in_the_network_is_asked_for_its_ways() {
    let (release, held) = channel();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.yaml");
    let address = holding(held).replace("127.0.0.1", "0.0.0.0");
    let settings = format!("navidrome: {{url: \"{address}\", password: pw}}\n");
    std::fs::write(&file, settings).unwrap();
    let mut core = Core::at(file, KeyStore::Memory);

    release.send(()).unwrap();
    core.connect();

    assert!(told(&mut core, says_server_ways), "the ways are never told");
}

/// An earlier check's answer may be about another address.
#[test]
fn a_late_answer_of_an_earlier_check_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);

    let told = core.take(Arrived::ServerWays(core.checks + 1));

    assert!(told.is_empty());
}

/// The window takes a connection whole: told again, it must not lose the haptik answer.
#[test]
fn the_ways_told_later_keep_the_haptik_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut core = Core::at(dir.path().join("settings.yaml"), KeyStore::Memory);
    core.checked(Checks {
        navidrome: Check::Failed(connect::Problem::Missing),
        audiomuse: Check::Off,
    });
    core.connect_haptik();

    let told = core.take(Arrived::ServerWays(core.checks));
    let json = told
        .iter()
        .find_map(|u| value_of(u, Property::Player(Live::Connection)));
    let told: Value = serde_json::from_str(json.expect("no connection told")).unwrap();

    assert_eq!(told["haptik"]["state"], "asked");
}
