//! The reception's thread: connect, read until the connection is lost, wait, again.

use std::io::Read;
use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use klang_http::{Agent, Ask, Failure, Reach, Response};

use crate::icy::{Icy, Part, text};
use crate::playlist::{self, Kind};
use crate::{Broke, Pace, Refusal, Shared, Sink, State, Station};

/// Bytes of a list that are read.
const LIST_MOST: u64 = 64 * 1024;
/// Bytes read at once.
const CHUNK: usize = 8 * 1024;
/// Characters of a name or type at most.
const HEADER_MOST: usize = 256;
/// A bitrate above this is nonsense.
const BITRATE_MOST: u32 = 100_000;
const OK: u16 = 200;
/// Unauthorized, forbidden, not found, gone, unavailable for legal reasons: a clear no.
const NO: [u16; 5] = [401, 403, 404, 410, 451];
/// A redirect still left after following: in circles, or to no web address.
const REDIRECTED: std::ops::Range<u16> = 300..400;

/// How one connection ended.
enum Lost {
    /// Ask again.
    ForNow(Broke),
    ForGood(Refusal),
    /// The tuner was stopped.
    Stopped,
}

pub(crate) fn run(address: &str, reach: Reach, sink: &Shared, pace: Pace, woken: &Receiver<()>) {
    let agent = Agent::reaching(reach);
    let mut wait = pace.first;
    loop {
        if !tell(sink, |sink| sink.state(State::Connecting)) {
            return;
        }
        let began = Instant::now();
        let why = match receive(&agent, address, sink, pace.list) {
            Lost::Stopped => return,
            Lost::ForGood(why) => {
                tell(sink, |sink| sink.state(State::GaveUp(why)));
                return;
            }
            Lost::ForNow(why) => why,
        };

        // One that lasted starts over; one that drops at once is asked ever less.
        if began.elapsed() >= pace.most {
            wait = pace.first;
        }
        if !tell(sink, |sink| sink.state(State::Retrying(why))) {
            return;
        }
        if woken.recv_timeout(wait) != Err(RecvTimeoutError::Timeout) {
            return;
        }
        wait = pace.after(wait);
    }
}

/// Calls the sink; false once the tuner was stopped.
fn tell(sink: &Shared, call: impl FnOnce(&mut dyn Sink)) -> bool {
    let mut sink = sink.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(sink) = sink.as_mut() else {
        return false;
    };
    call(sink.as_mut());
    true
}

/// One connection, from the address to its last byte.
fn receive(agent: &Agent, address: &str, sink: &Shared, list_time: Duration) -> Lost {
    let (reply, end) = match ask(agent, address) {
        Ok(answer) => answer,
        Err(lost) => return lost,
    };
    let Some(kind) = playlist::kind(&header(&reply, "content-type"), &end) else {
        return play(reply, sink);
    };
    if kind == Kind::Hls {
        return Lost::ForGood(Refusal::Unsupported);
    }

    let list = match read_list(reply, sink, list_time) {
        Ok(list) => list,
        Err(lost) => return lost,
    };
    let list = String::from_utf8_lossy(&list);
    let Some(entry) = playlist::first_entry(kind, &list) else {
        return Lost::ForGood(Refusal::Unsupported);
    };
    let (reply, end) = match ask(agent, entry) {
        Ok(answer) => answer,
        Err(lost) => return lost,
    };
    // One level only.
    if playlist::kind(&header(&reply, "content-type"), &end).is_some() {
        return Lost::ForGood(Refusal::Unsupported);
    }

    play(reply, sink)
}

/// The first bytes of a list, read within `most`: one that trickles in would else hold the
/// thread long after `stop`.
fn read_list(reply: Response, sink: &Shared, most: Duration) -> Result<Vec<u8>, Lost> {
    let began = Instant::now();
    let mut body = reply.into_body().into_reader().take(LIST_MOST);
    let mut list = Vec::new();
    let mut chunk = [0; CHUNK];
    loop {
        if !tell(sink, |_| {}) {
            return Err(Lost::Stopped);
        }
        if began.elapsed() >= most {
            return Err(Lost::ForNow(Broke::TimedOut));
        }
        match body.read(&mut chunk) {
            Ok(0) => return Ok(list),
            Ok(count) => list.extend_from_slice(&chunk[..count]),
            Err(why) => return Err(Lost::ForNow(broke(&why))),
        }
    }
}

/// The answer to `address` if it is one to read.
fn ask(agent: &Agent, address: &str) -> Result<(Response, String), Lost> {
    if !playlist::is_web(address) {
        return Err(Lost::ForGood(Refusal::BadAddress));
    }
    let (reply, end) = match agent.stream(address, Ask::Titles) {
        Ok(answer) => answer,
        Err(Failure::BadUrl) => return Err(Lost::ForGood(Refusal::BadAddress)),
        Err(Failure::Unreachable) => return Err(Lost::ForNow(Broke::Unreachable)),
        Err(Failure::TimedOut) => return Err(Lost::ForNow(Broke::TimedOut)),
    };

    match reply.status().as_u16() {
        OK => Ok((reply, end)),
        status if NO.contains(&status) => Err(Lost::ForGood(Refusal::Gone(status))),
        status if REDIRECTED.contains(&status) => Err(Lost::ForGood(Refusal::Unsupported)),
        status => Err(Lost::ForNow(Broke::Status(status))),
    }
}

/// How reading the body failed.
fn broke(why: &std::io::Error) -> Broke {
    match why.kind() {
        std::io::ErrorKind::TimedOut => Broke::TimedOut,
        _ => Broke::Ended,
    }
}

/// A header as text, empty if it is not there.
fn header(reply: &Response, name: &str) -> String {
    reply
        .headers()
        .get(name)
        .map_or_else(String::new, |value| text(value.as_bytes(), HEADER_MOST))
}

/// Hands the stream to the sink until it is lost.
fn play(reply: Response, sink: &Shared) -> Lost {
    let station = Station {
        name: Some(header(&reply, "icy-name")).filter(|name| !name.is_empty()),
        // Some send it twice: `128,128`.
        bitrate_kbps: header(&reply, "icy-br")
            .split(',')
            .next()
            .and_then(|first| first.trim().parse().ok())
            .filter(|kbps| (1..=BITRATE_MOST).contains(kbps)),
        content_type: header(&reply, "content-type"),
    };
    if station.content_type.starts_with("text/") {
        return Lost::ForGood(Refusal::Unsupported);
    }
    let mut icy = Icy::new(header(&reply, "icy-metaint").parse().unwrap_or(0));
    let connected = tell(sink, |sink| {
        sink.connected(&station);
        sink.state(State::Playing);
    });
    if !connected {
        return Lost::Stopped;
    }

    let mut body = reply.into_body().into_reader();
    let mut chunk = [0; CHUNK];
    loop {
        let count = match body.read(&mut chunk) {
            Ok(0) => return Lost::ForNow(Broke::Ended),
            Err(why) => return Lost::ForNow(broke(&why)),
            Ok(count) => count,
        };
        let told = tell(sink, |sink| {
            icy.feed(&chunk[..count], |part| match part {
                Part::Audio(bytes) => sink.audio(bytes),
                Part::Title(title) => sink.title(&title),
            });
        });
        if !told {
            return Lost::Stopped;
        }
    }
}
