//! What goes over the wire, read by a listener on this machine.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

/// One request as it arrived.
pub struct Seen {
    /// Example: `POST /rest/ping HTTP/1.1`.
    pub line: String,
    /// Lower case.
    pub headers: String,
    pub body: String,
}

/// Status line and extra headers, then the body.
pub type Answer = (String, &'static str);

pub fn ok(body: &'static str) -> Answer {
    ("200 OK".to_string(), body)
}

pub fn redirect(status: u16, to: &str) -> Answer {
    (format!("{status} Moved\r\nLocation: {to}"), "")
}

/// A server on 127.0.0.1 that answers one request per entry of `replies`, in order, each
/// after `wait`. Gives its port and what it saw.
pub fn server(wait: Duration, replies: Vec<Answer>) -> (u16, Receiver<Seen>) {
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
