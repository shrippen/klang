//! What Navidrome gets, read by a listener on this machine.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use klang_http::testing::{Seen, ok, server};

use crate::*;

const PING: &str = include_str!("../../tests/fixtures/ping.json");

/// A server that answers one ping.
fn pinged() -> (u16, Receiver<Seen>) {
    server(Duration::ZERO, vec![ok(PING)])
}

fn client(url: String) -> Client {
    let config = Config {
        url,
        user: "ada".to_string(),
        password: "hunter2-secret".to_string(),
    };

    Client::new(&config).unwrap()
}

#[test]
fn the_error_for_another_host_says_what_to_do() {
    let text = Error::Status(301).to_string();
    assert!(text.contains("address in the settings"), "{text}");
}

#[test]
fn the_parameters_are_in_the_body_not_the_address() {
    let (port, seen) = pinged();
    client(format!("http://127.0.0.1:{port}")).ping().unwrap();

    let request = seen.recv().unwrap();
    assert_eq!(request.line, "POST /rest/ping HTTP/1.1");
    assert!(
        request
            .headers
            .contains("content-type: application/x-www-form-urlencoded"),
        "{}",
        request.headers
    );
    for key in ["u=ada", "&t=", "&s=", "&f=json"] {
        assert!(request.body.contains(key), "{key} not in the body");
    }
}

#[test]
fn a_long_song_list_leaves_the_address_short() {
    let (port, seen) = pinged();
    let ids: Vec<String> = (0..400).map(|n| format!("{n:022}")).collect();
    client(format!("http://127.0.0.1:{port}"))
        .set_playlist_songs("p-1", &ids)
        .unwrap();

    let request = seen.recv().unwrap();
    let length = request.line.len();
    assert!(length < 100, "the request line is {length} bytes long");
    assert_eq!(request.body.matches("songId=").count(), ids.len());
}
