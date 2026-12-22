//! What the log may hold. In a program of its own: a process has one log.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

use env_logger::{Builder, Target};
use klang_player::logging;
use log::LevelFilter;

const PASSWORD: &str = "open-sesame";
const TOKEN: &str = "muse-token";
const HOST: &str = "127.0.0.1";

#[derive(Clone, Default)]
struct Page(Arc<Mutex<Vec<u8>>>);

impl Write for Page {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The next request at `listener`, head and form in one text; it is answered with `{}`.
fn answer(listener: &TcpListener) -> String {
    let mut stream = listener.accept().unwrap().0;
    let mut from = BufReader::new(stream.try_clone().unwrap());
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert!(from.read_line(&mut head).unwrap() > 0, "cut off: {head}");
    }

    let lower = head.to_ascii_lowercase();
    let length = lower
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"));
    let mut form = vec![0; length.map_or(0, |n| n.trim().parse().unwrap())];
    from.read_exact(&mut form).unwrap();
    let reply = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
    stream.write_all(reply.as_bytes()).unwrap();

    head + &String::from_utf8(form).unwrap()
}

/// With everything asked for (`RUST_LOG=trace`), a request to each server leaves neither
/// login nor address. ureq writes what it sends in rows of a few letters, which may split a
/// secret: it must write nothing at all.
#[test]
fn no_login_reaches_the_log() {
    let page = Page::default();
    let log = Builder::new()
        .filter_level(LevelFilter::Trace)
        .target(Target::Pipe(Box::new(page.clone())))
        .build();
    log::set_max_level(LevelFilter::Trace);
    log::set_boxed_logger(logging::quiet(log)).unwrap();
    log::trace!(target: "klang_player", "klang's own trace");

    let listener = TcpListener::bind((HOST, 0)).unwrap();
    let address = format!("http://{HOST}:{}", listener.local_addr().unwrap().port());
    let asked = thread::spawn(move || [answer(&listener), answer(&listener)]);
    let navidrome = klang_navidrome::Client::new(&klang_navidrome::Config {
        url: address.clone(),
        user: "me".into(),
        password: PASSWORD.into(),
    });
    let _ = navidrome.unwrap().ping();
    let muse = klang_audiomuse::Client::new(&address, TOKEN);
    let _ = muse.unwrap().health();

    // Both were asked with their login, so there was something to leak.
    let [ping, health] = asked.join().unwrap();
    let login = ping.split('&').find_map(|part| part.strip_prefix("t="));
    let login = login.expect("the login of Navidrome");
    assert!(health.contains(TOKEN), "{health}");

    let text = String::from_utf8(page.0.lock().unwrap().clone()).unwrap();
    assert!(text.contains("klang's own trace"), "{text}");
    for secret in [PASSWORD, TOKEN, login, HOST, "ureq"] {
        assert!(!text.contains(secret), "{secret} is in the log:\n{text}");
    }
}
