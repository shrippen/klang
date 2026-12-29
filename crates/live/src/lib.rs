//! Receives a radio station and hands its bytes and titles to a [`Sink`]. Knows no
//! player, no engine and no server; it asks through `klang-http`. Nothing here logs: a
//! station's address may be private and hold a password.
//!
//! ```text
//!  tune(address) ─▶ thread: list (.m3u/.pls)? ─▶ stream ─▶ ICY titles out ─▶ Sink
//!                      ▲                            │ lost
//!                      └──── waits 1, 2, 4 … 30 s ◀─┘        a clear no ─▶ gives up
//! ```

pub use klang_http::Reach;

mod icy;
mod playlist;
mod reception;
#[cfg(test)]
mod tests;

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The first wait before asking again, and the longest.
const PACE: Pace = Pace {
    first: Duration::from_secs(1),
    most: Duration::from_secs(30),
    list: Duration::from_secs(10),
};

/// Who takes what a station sends. Called from the reception's thread (from [`tune`] itself
/// if that does not start), never after [`Tuner::stop`] returned; a call must not wait, or
/// `stop` waits with it.
pub trait Sink: Send + 'static {
    /// A connection stands: the audio from now on is a stream of its own, with a header
    /// and perhaps a format of its own.
    fn connected(&mut self, station: &Station);
    fn audio(&mut self, bytes: &[u8]);
    /// What runs now, as the station names it; empty: nothing any more.
    fn title(&mut self, title: &str);
    fn state(&mut self, state: State);
}

/// What a station says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Station {
    pub name: Option<String>,
    pub bitrate_kbps: Option<u32>,
    /// The MIME type, e.g. `audio/mpeg`; empty if it names none.
    pub content_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connecting,
    Playing,
    /// The connection is lost or failed: waiting to ask again.
    Retrying(Broke),
    /// Nothing follows.
    GaveUp(Refusal),
}

/// Why the last try gave no more audio, though another may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broke {
    Unreachable,
    TimedOut,
    /// The server answers, with this HTTP status.
    Status(u16),
    /// The connection was closed or broke off.
    Ended,
}

impl std::fmt::Display for Broke {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Broke::Unreachable => f.write_str("no connection to the station"),
            Broke::TimedOut => f.write_str("the station does not answer in time"),
            Broke::Status(status) => write!(f, "the station answers HTTP {status}"),
            Broke::Ended => f.write_str("the connection was ended"),
        }
    }
}

/// Why asking again would not help.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The server says no, with this HTTP status.
    Gone(u16),
    /// HLS, a list of lists, a web page: nothing klang plays.
    Unsupported,
    /// Not an http or https address, or one the station's origin may not lead to.
    BadAddress,
    /// The system gives no thread to receive with.
    NoThread,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Gone(status) => write!(f, "the station is gone (HTTP {status})"),
            Refusal::Unsupported => f.write_str("klang cannot play this kind of station"),
            Refusal::BadAddress => f.write_str("the station's address is not valid"),
            Refusal::NoThread => f.write_str("no thread to receive the station with"),
        }
    }
}

/// The waits between tries: each twice the last, up to `most`.
#[derive(Debug, Clone, Copy)]
struct Pace {
    first: Duration,
    most: Duration,
    list: Duration,
}

impl Pace {
    fn after(&self, last: Duration) -> Duration {
        (last * 2).min(self.most)
    }
}

/// The sink as the reception's thread and `stop` share it; none once stopped.
type Shared = Arc<Mutex<Option<Box<dyn Sink>>>>;

/// A station being received; dropping it stops.
pub struct Tuner {
    sink: Shared,
    /// Dropped with the tuner, which ends a wait.
    _wake: Sender<()>,
}

impl Tuner {
    /// Returns at once, also while a connection hangs: its thread ends by itself.
    pub fn stop(self) {}
}

impl Drop for Tuner {
    fn drop(&mut self) {
        self.sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

/// Receives the station at `address`, which may name a `.m3u` or `.pls` list. `reach` holds
/// for every address on the way: a list's entry, a redirect.
pub fn tune(address: &str, reach: Reach, sink: impl Sink) -> Tuner {
    tune_paced(address, reach, sink, PACE)
}

fn tune_paced(address: &str, reach: Reach, sink: impl Sink, pace: Pace) -> Tuner {
    let sink: Shared = Arc::new(Mutex::new(Some(Box::new(sink))));
    let (wake, woken) = mpsc::channel();
    let address = address.trim().to_string();
    let theirs = sink.clone();
    let spawned = thread::Builder::new()
        .name("klang-live".into())
        .spawn(move || reception::run(&address, reach, &theirs, pace, &woken));
    if spawned.is_err()
        && let Some(sink) = sink.lock().unwrap_or_else(PoisonError::into_inner).as_mut()
    {
        sink.state(State::GaveUp(Refusal::NoThread));
    }

    Tuner { sink, _wake: wake }
}
