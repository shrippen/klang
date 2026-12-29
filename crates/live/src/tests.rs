//! Against a station made up on 127.0.0.1.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::icy::{Icy, Part};
use super::playlist::{self, Kind};
use super::*;

const WAIT: Duration = Duration::from_secs(3);
const PACE: Pace = Pace {
    first: Duration::from_millis(10),
    most: Duration::from_millis(40),
    list: Duration::from_secs(20),
};

/// What a station does with one connection.
type Act = Box<dyn FnOnce(&mut TcpStream) + Send>;

/// Serves one connection per act, in order; gives its address and the request heads.
fn station(acts: Vec<Act>) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (seen, requests) = mpsc::channel();
    thread::spawn(move || {
        for act in acts {
            let mut stream = listener.accept().unwrap().0;
            let mut from = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                if from.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                head.push_str(&line.to_ascii_lowercase());
            }
            let _ = seen.send(head);
            act(&mut stream);
        }
    });
    (address, requests)
}

/// An answer that ends with the connection.
fn reply(head: &str, body: &[u8]) -> Act {
    let head = format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
    let body = body.to_vec();
    Box::new(move |stream| {
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    })
}

#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Connected(Station),
    Audio(Vec<u8>),
    Title(String),
    State(State),
}

struct Record(Sender<Seen>);

impl Sink for Record {
    fn connected(&mut self, station: &Station) {
        let _ = self.0.send(Seen::Connected(station.clone()));
    }
    fn audio(&mut self, bytes: &[u8]) {
        let _ = self.0.send(Seen::Audio(bytes.to_vec()));
    }
    fn title(&mut self, title: &str) {
        let _ = self.0.send(Seen::Title(title.to_string()));
    }
    fn state(&mut self, state: State) {
        let _ = self.0.send(Seen::State(state));
    }
}

fn listen(address: &str) -> (Tuner, Receiver<Seen>) {
    let (tx, seen) = mpsc::channel();
    (tune_paced(address, Reach::Anywhere, Record(tx), PACE), seen)
}

/// Everything told until `last` holds.
fn until(seen: &Receiver<Seen>, last: impl Fn(&Seen) -> bool) -> Vec<Seen> {
    let mut all = Vec::new();
    loop {
        let next = seen.recv_timeout(WAIT);
        let next = next.unwrap_or_else(|_| panic!("not told; so far {all:?}"));
        let done = last(&next);
        all.push(next);
        if done {
            return all;
        }
    }
}

fn audio(seen: &[Seen]) -> Vec<u8> {
    let bytes = seen.iter().filter_map(|seen| match seen {
        Seen::Audio(bytes) => Some(bytes.clone()),
        _ => None,
    });
    bytes.flatten().collect()
}

fn gave_up(address: &str) -> Refusal {
    let (_tuner, seen) = listen(address);
    let all = until(&seen, |s| matches!(s, Seen::State(State::GaveUp(_))));
    let Some(Seen::State(State::GaveUp(why))) = all.last() else {
        unreachable!();
    };
    *why
}

/// A metadata block as a station sends it.
fn meta(text: &[u8]) -> Vec<u8> {
    let blocks = text.len().div_ceil(16);
    let mut block = vec![blocks as u8];
    block.extend_from_slice(text);
    block.resize(1 + blocks * 16, 0);
    block
}

#[test]
fn a_station_tells_its_name_audio_and_titles() {
    let mut body = b"abcdefgh".to_vec();
    body.extend(meta(b"StreamTitle='Caf\xe9 - Don't';StreamUrl='';"));
    body.extend(b"ijklmnop");
    body.extend(meta(b""));
    body.extend(b"qr");
    let mut head = b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-br: 128,128\r\n".to_vec();
    head.extend(b"icy-metaint: 8\r\nicy-name: Radio \xc9t\xe9\r\nConnection: close\r\n\r\n");
    head.extend(body);
    let act: Act = Box::new(move |stream| {
        for byte in head.chunks(3) {
            let _ = stream.write_all(byte);
        }
    });
    let (address, requests) = station(vec![act]);

    let (_tuner, seen) = listen(&address);
    let all = until(&seen, |s| matches!(s, Seen::State(State::Retrying(_))));

    assert!(
        requests
            .recv_timeout(WAIT)
            .unwrap()
            .contains("icy-metadata: 1")
    );
    assert_eq!(audio(&all), b"abcdefghijklmnopqr");
    assert!(all.contains(&Seen::Title("Café - Don't".into())), "{all:?}");
    assert!(all.contains(&Seen::Connected(Station {
        name: Some("Radio Été".into()),
        bitrate_kbps: Some(128),
        content_type: "audio/mpeg".into(),
    })));
    assert_eq!(all[0], Seen::State(State::Connecting));
    assert!(all.contains(&Seen::State(State::Playing)));
}

#[test]
fn metadata_is_found_across_any_cut() {
    let mut stream = b"0123".to_vec();
    stream.extend(meta("StreamTitle='Ünï';".as_bytes()));
    stream.extend(b"4567");
    stream.extend(meta(b""));
    stream.extend(b"89");

    for size in 1..=stream.len() {
        let mut icy = Icy::new(4);
        let (mut audio, mut titles) = (Vec::new(), Vec::new());
        for chunk in stream.chunks(size) {
            icy.feed(chunk, |part| match part {
                Part::Audio(bytes) => audio.extend_from_slice(bytes),
                Part::Title(title) => titles.push(title),
            });
        }
        assert_eq!(audio, b"0123456789", "cut every {size}");
        assert_eq!(titles, vec!["Ünï".to_string()], "cut every {size}");
    }
}

#[test]
fn a_playlist_is_followed_one_deep() {
    for (path, list) in [
        ("/l.m3u", "#EXTM3U\r\n#EXTINF:-1,A\r\nfile:///x\r\n{to}\r\n"),
        (
            "/l.pls",
            "[playlist]\nNumberOfEntries=1\nFile1={to}\nTitle1=A\n",
        ),
    ] {
        let (target, _) = station(vec![reply("200 OK\r\nContent-Type: audio/aac", b"aac")]);
        let list = list.replace("{to}", &target);
        let head = "200 OK\r\nContent-Type: text/plain";
        let (address, _) = station(vec![reply(head, list.as_bytes())]);

        let (_tuner, seen) = listen(&format!("{address}{path}"));
        let all = until(&seen, |s| matches!(s, Seen::Audio(_)));

        assert_eq!(audio(&all), b"aac", "{path}");
    }
}

#[test]
fn lists_are_known_by_type_or_name() {
    let kind = playlist::kind;

    assert_eq!(kind("audio/x-mpegurl", "http://a/x"), Some(Kind::M3u));
    assert_eq!(
        kind("audio/x-scpls; charset=x", "http://a/x"),
        Some(Kind::Pls)
    );
    assert_eq!(kind("text/plain", "http://a/x.PLS?y=.m3u"), Some(Kind::Pls));
    assert_eq!(kind("", "http://a/x.m3u8"), Some(Kind::Hls));
    assert_eq!(
        kind("application/vnd.apple.mpegurl", "http://a/x"),
        Some(Kind::Hls)
    );
    assert_eq!(kind("audio/mpeg", "http://a/x.m3u"), None);
    assert_eq!(kind("", "http://a.m3u/x"), None);
}

#[test]
fn hls_and_a_list_of_lists_are_not_supported() {
    let hls = b"#EXTM3U\n#EXT-X-TARGETDURATION:10\nhttp://127.0.0.1/a.ts\n";
    let (by_body, _) = station(vec![reply("200 OK", hls)]);
    assert_eq!(gave_up(&format!("{by_body}/l.m3u")), Refusal::Unsupported);

    let (by_name, _) = station(vec![reply("200 OK", b"")]);
    assert_eq!(gave_up(&format!("{by_name}/l.m3u8")), Refusal::Unsupported);

    let (inner, _) = station(vec![reply("200 OK\r\nContent-Type: audio/x-mpegurl", b"")]);
    let (outer, _) = station(vec![reply("200 OK", inner.as_bytes())]);
    assert_eq!(gave_up(&format!("{outer}/l.m3u")), Refusal::Unsupported);
}

#[test]
fn a_web_page_is_no_station() {
    let (address, _) = station(vec![reply("200 OK\r\nContent-Type: text/html", b"<html>")]);

    assert_eq!(gave_up(&address), Refusal::Unsupported);
}

/// A list without end is read only so far.
#[test]
fn an_endless_list_is_cut_off() {
    let endless: Act = Box::new(|stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
        while stream.write_all(&[b'#'; 4096]).is_ok() {}
    });
    let (address, _) = station(vec![endless]);

    assert_eq!(gave_up(&format!("{address}/l.m3u")), Refusal::Unsupported);
}

#[test]
fn a_clear_no_ends_it() {
    let (address, _) = station(vec![reply("404 Not Found", b"")]);

    assert_eq!(gave_up(&address), Refusal::Gone(404));
    assert_eq!(gave_up("ftp://radio.lan/x"), Refusal::BadAddress);
}

#[test]
fn a_busy_or_lost_station_is_asked_again() {
    let (address, _) = station(vec![
        reply("503 Busy", b""),
        reply("200 OK\r\nContent-Type: audio/mpeg", b"one"),
        reply("200 OK\r\nContent-Type: audio/aac", b"two"),
    ]);

    let (_tuner, seen) = listen(&address);
    let all = until(&seen, |s| *s == Seen::Audio(b"two".to_vec()));

    let connected = all.iter().filter(|s| matches!(s, Seen::Connected(_)));
    assert_eq!(connected.count(), 2);
    assert!(
        all.iter()
            .any(|s| matches!(s, Seen::State(State::Retrying(_))))
    );
    assert_eq!(audio(&all), b"onetwo");
}

/// A station anyone may have written does not lead home.
#[test]
fn a_station_from_outside_does_not_lead_in() {
    let (address, requests) = station(vec![Box::new(|_| ())]);
    let (tx, seen) = mpsc::channel();
    let _tuner = tune_paced(&address, Reach::Outside, Record(tx), PACE);

    let connecting = Seen::State(State::Connecting);
    until(&seen, |s| *s == connecting);
    let next = seen.recv_timeout(WAIT).unwrap();
    assert_eq!(next, Seen::State(State::GaveUp(Refusal::BadAddress)));
    assert!(requests.try_recv().is_err(), "asked");
}

#[test]
fn the_waits_grow_to_a_limit() {
    let pace = Pace {
        first: Duration::from_secs(1),
        most: Duration::from_secs(30),
        list: Duration::from_secs(10),
    };
    let mut wait = pace.first;
    let waits: Vec<u64> = (0..7)
        .map(|_| {
            let now = wait;
            wait = pace.after(wait);
            now.as_secs()
        })
        .collect();

    assert_eq!(waits, vec![1, 2, 4, 8, 16, 30, 30]);
}

#[test]
fn stop_returns_at_once_and_nothing_follows() {
    let silent: Act = Box::new(|_| thread::sleep(WAIT * 2));
    let (address, requests) = station(vec![silent]);
    let (tuner, seen) = listen(&address);
    requests.recv_timeout(WAIT).unwrap();

    let asked = Instant::now();
    tuner.stop();

    assert!(asked.elapsed() < Duration::from_millis(500));
    until(&seen, |s| *s == Seen::State(State::Connecting));
    assert_eq!(seen.recv_timeout(WAIT), Err(RecvTimeoutError::Disconnected));
}

/// A list that comes byte by byte; says when its reader hung up.
fn trickle() -> (Act, Receiver<()>) {
    let (gone, hung_up) = mpsc::channel();
    let act: Act = Box::new(move |stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
        let deadline = Instant::now() + WAIT * 2;
        while stream.write_all(b"#").is_ok() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if Instant::now() < deadline {
            let _ = gone.send(());
        }
    });
    (act, hung_up)
}

#[test]
fn stop_ends_the_reading_of_a_list() {
    let (act, hung_up) = trickle();
    let (address, requests) = station(vec![act]);
    let (tuner, _seen) = listen(&format!("{address}/l.m3u"));
    requests.recv_timeout(WAIT).unwrap();

    tuner.stop();

    assert_eq!(hung_up.recv_timeout(WAIT), Ok(()), "still reading");
}

#[test]
fn a_list_that_takes_too_long_is_given_up_for_now() {
    let (act, _hung_up) = trickle();
    let (address, _) = station(vec![act]);
    let pace = Pace {
        list: Duration::from_millis(200),
        ..PACE
    };
    let (tx, seen) = mpsc::channel();

    let _tuner = tune_paced(
        &format!("{address}/l.m3u"),
        Reach::Anywhere,
        Record(tx),
        pace,
    );

    until(&seen, |s| matches!(s, Seen::State(State::Retrying(_))));
}

/// Every new try says why the one before gave nothing more.
#[test]
fn it_says_why_it_asks_again() {
    let why = |address: &str| {
        let (_tuner, seen) = listen(address);
        let all = until(&seen, |s| matches!(s, Seen::State(State::Retrying(_))));
        let Some(Seen::State(State::Retrying(why))) = all.last() else {
            unreachable!();
        };
        *why
    };
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    assert_eq!(why(&closed), Broke::Unreachable);

    let (busy, _requests) = station(vec![reply("503 Service Unavailable", b"")]);
    assert_eq!(why(&busy), Broke::Status(503));
    let (ends, _requests) = station(vec![reply("200 OK", b"abc")]);
    assert_eq!(why(&ends), Broke::Ended);
}

/// A new connection may name no title: that is news after the one before.
#[test]
fn an_empty_first_title_is_told() {
    let mut stream = b"0123".to_vec();
    stream.extend(meta(b"StreamTitle='';"));
    let mut titles = Vec::new();
    Icy::new(4).feed(&stream, |part| {
        if let Part::Title(title) = part {
            titles.push(title);
        }
    });
    assert_eq!(titles, [String::new()]);
}
