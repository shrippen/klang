//! What goes over the wire, read by a listener on this machine.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use super::{Request, Transport, Ureq, redirect_target};
use crate::*;

const PING: &str = include_str!("../../tests/fixtures/ping.json");

/// One request as it arrived.
struct Seen {
    /// Example: `POST /rest/ping HTTP/1.1`.
    line: String,
    headers: String,
    body: String,
}

/// A server on 127.0.0.1 that answers one request per entry of `replies`, in order:
/// status line and extra headers, then the body. Gives its port and what it saw.
fn server(replies: Vec<(String, &'static str)>) -> (u16, Receiver<Seen>) {
    slow_server(Duration::ZERO, replies)
}

/// The same, `wait` before each answer.
fn slow_server(wait: Duration, replies: Vec<(String, &'static str)>) -> (u16, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        for (head, body) in replies {
            let mut stream = listener.accept().unwrap().0;
            tx.send(read_request(&mut BufReader::new(&stream))).unwrap();
            let reply = format!(
                "HTTP/1.1 {head}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            thread::sleep(wait);
            // The asker may have given up by now.
            let _ = stream.write_all(reply.as_bytes());
        }
    });

    (port, rx)
}

fn read_request(from: &mut impl BufRead) -> Seen {
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    let mut headers = String::new();
    let mut length = 0;
    loop {
        let mut header = String::new();
        from.read_line(&mut header).unwrap();
        let header = header.to_ascii_lowercase();
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
        if header.trim().is_empty() {
            break;
        }
        headers.push_str(&header);
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).unwrap();

    Seen {
        line: line.trim_end().to_string(),
        headers,
        body: String::from_utf8(body).unwrap(),
    }
}

fn client(url: String) -> Client {
    let config = Config {
        url,
        user: "ada".to_string(),
        password: "hunter2-secret".to_string(),
    };

    Client::new(&config).unwrap()
}

fn ok() -> (String, &'static str) {
    ("200 OK".to_string(), PING)
}

fn redirect(status: u16, to: &str) -> (String, &'static str) {
    (format!("{status} Moved\r\nLocation: {to}"), "")
}

#[test]
fn a_redirect_is_answered_with_the_same_body() {
    for status in [301, 302, 307, 308] {
        let (port, seen) = server(vec![redirect(status, "/moved/rest/ping"), ok()]);
        client(format!("http://127.0.0.1:{port}")).ping().unwrap();

        let first = seen.recv().unwrap();
        let second = seen.recv().unwrap();
        assert_eq!(second.line, "POST /moved/rest/ping HTTP/1.1", "{status}");
        assert_eq!(second.body, first.body, "{status}");
    }
}

#[test]
fn a_redirect_to_another_host_is_an_error_and_gets_nothing() {
    let (other, unseen) = server(vec![ok()]);
    // `localhost` is another host name than the one asked.
    let elsewhere = format!("http://localhost:{other}/rest/ping");
    let (port, _seen) = server(vec![redirect(301, &elsewhere)]);

    let answer = client(format!("http://127.0.0.1:{port}")).ping();

    assert_eq!(answer, Err(Error::Status(301)));
    assert!(unseen.try_recv().is_err());
}

#[test]
fn the_error_for_another_host_says_what_to_do() {
    let text = Error::Status(301).to_string();
    assert!(text.contains("address in the settings"), "{text}");
}

/// Two waits, each below the limit, together above it.
#[test]
fn the_limit_holds_over_redirects() {
    const LIMIT: Duration = Duration::from_millis(1000);
    const WAIT: Duration = Duration::from_millis(700);
    let (port, _seen) = slow_server(WAIT, vec![redirect(302, "/rest/ping"), ok()]);
    let request = Request {
        url: format!("http://127.0.0.1:{port}/rest/ping"),
        form: Vec::new(),
        timeout: Some(LIMIT),
    };

    let answer = Ureq::new().send(&request).map(|reply| reply.status);

    assert_eq!(answer, Err(Error::TimedOut));
}

#[test]
fn a_redirect_without_a_host_stays_on_the_server() {
    let to = |location| redirect_target("https://navi.lan/music/rest/ping?x=/1", location);

    let beside = to("pong");
    assert_eq!(beside.as_deref(), Some("https://navi.lan/music/rest/pong"));
    let root = to("/rest/ping");
    assert_eq!(root.as_deref(), Some("https://navi.lan/rest/ping"));
    let same = to("//navi.lan/rest/ping");
    assert_eq!(same.as_deref(), Some("https://navi.lan/rest/ping"));
    assert_eq!(to("//other.lan/rest/ping"), None);
}

#[test]
fn redirects_end() {
    let again = || redirect(302, "/rest/ping");
    let (port, _seen) = server(vec![again(), again(), again(), again()]);

    let answer = client(format!("http://127.0.0.1:{port}")).ping();

    assert_eq!(answer, Err(Error::Status(302)));
}

#[test]
fn a_redirect_may_go_to_https_but_not_back() {
    let to_https = redirect_target("http://navi.lan/rest/ping", "https://Navi.lan/rest/ping");
    let to_http = redirect_target("https://navi.lan/rest/ping", "http://navi.lan/rest/ping");

    assert_eq!(to_https.as_deref(), Some("https://Navi.lan/rest/ping"));
    assert_eq!(to_http, None);
}

#[test]
fn the_parameters_are_in_the_body_not_the_address() {
    let (port, seen) = server(vec![ok()]);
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
    let (port, seen) = server(vec![ok()]);
    let ids: Vec<String> = (0..400).map(|n| format!("{n:022}")).collect();
    client(format!("http://127.0.0.1:{port}"))
        .set_playlist_songs("p-1", &ids)
        .unwrap();

    let request = seen.recv().unwrap();
    let length = request.line.len();
    assert!(length < 100, "the request line is {length} bytes long");
    assert_eq!(request.body.matches("songId=").count(), ids.len());
}
