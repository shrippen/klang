//! What AudioMuse-AI gets when something before it redirects.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use klang_http::testing::{Answer, Seen, ok, redirect, server};

use crate::*;

const CLAP: &str = include_str!("../../tests/fixtures/clap-search.json");
const SIMILAR: &str = include_str!("../../tests/fixtures/similar-tracks.json");
const BEARER: &str = "authorization: bearer s3cret";

/// The redirect, then the answer from the new address, and the client that asks.
fn moved(status: u16, to: &str, then: Answer) -> (Client, Receiver<Seen>) {
    let (port, seen) = server(Duration::ZERO, vec![redirect(status, to), then]);
    let client = Client::new(&format!("http://127.0.0.1:{port}"), "s3cret").unwrap();

    (client, seen)
}

#[test]
fn a_redirected_search_keeps_words_and_token() {
    for status in [301, 302, 307, 308] {
        let (client, seen) = moved(status, "/muse/api/clap/search", ok(CLAP));
        let answer = client.search_text("rain", 3);

        let first = seen.recv().unwrap();
        let second = seen.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            second.line, "POST /muse/api/clap/search HTTP/1.1",
            "{status}"
        );
        assert_eq!(second.body, first.body, "{status}");
        assert!(second.headers.contains(BEARER), "{status}: no token");
        assert!(answer.is_ok(), "{status}: {answer:?}");
    }
}

#[test]
fn a_redirected_lookup_keeps_question_and_token() {
    let to = "/muse/api/similar_tracks?item_id=a&n=3";
    let (client, seen) = moved(301, to, ok(SIMILAR));
    client.similar("a", 3).unwrap();

    let first = seen.recv().unwrap();
    let second = seen.recv().unwrap();
    assert_eq!(first.line, "GET /api/similar_tracks?item_id=a&n=3 HTTP/1.1");
    assert_eq!(second.line, format!("GET {to} HTTP/1.1"));
    assert!(second.headers.contains(BEARER), "no token");
}

/// As with Navidrome: words and token stay with the host the person named.
#[test]
fn a_redirect_to_another_host_says_what_to_do() {
    let (client, _seen) = moved(301, "http://other.invalid/api/clap/search", ok(CLAP));
    let why = client.search_text("rain", 3).unwrap_err();

    assert_eq!(why, Error::Status(301));
    let text = why.to_string();
    assert!(text.contains("address in the settings"), "{text}");
}

#[test]
fn debug_shows_no_token() {
    let request = crate::http::Request {
        method: crate::http::Method::Get,
        url: "http://muse.example".into(),
        query: Vec::new(),
        body: None,
        bearer: "s3cret".into(),
        timeout: Duration::ZERO,
    };
    let shown = format!("{request:?}");
    assert!(
        shown.contains("***") && !shown.contains("s3cret"),
        "{shown}"
    );
}
