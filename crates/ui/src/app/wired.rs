//! The window's way to its service: `klangd` found on the socket or started, then the link.
//!
//! ```text
//!   connect ── nobody there ─▶ start klangd (once) ─▶ connect again ..
//!      │
//!      ├── Welcome ─▶ the link
//!      ├── Taken ───▶ another window is open: this program ends
//!      └── the end of the stream (a klangd on its way out) ─▶ connect again
//! ```

use std::cell::RefCell;
use std::io;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use klang_wire::{BUSY_EXIT, FrameError, Lines, Query, Reply, ToWindow, World};

use crate::link::{Link, Served};

#[cfg(test)]
mod tests;

/// The service's program, beside this one.
const SERVICE: &str = "klangd";
const DEMO_SWITCH: &str = "--demo";
/// For klangd to take the connection.
const CONNECT_WAIT: Duration = Duration::from_secs(20);
const RETRY: Duration = Duration::from_millis(50);
/// For klangd to end once its window is gone: it writes the queue.
const END_WAIT: Duration = Duration::from_secs(15);
/// The greeting and the first answer may wait for the key store to be unlocked.
const OPENING_WAIT: Duration = Duration::from_secs(300);

thread_local! {
    /// The link met before Qt started, for the `KlangApp` that QML makes on the same thread.
    static MET: RefCell<Option<Link>> = const { RefCell::new(None) };
}

/// How meeting the service went.
#[derive(PartialEq)]
pub(crate) enum Meeting {
    /// This window goes on, also if the service cannot be reached: it says why.
    Served,
    /// Another window is open.
    Taken,
}

/// What the socket led to.
enum Reached {
    Link(Box<Link>),
    Taken,
}

/// The first message of a service.
enum Greeting {
    Welcome(Lines<UnixStream>),
    Taken,
    /// It ended before it said anything.
    Ended,
}

/// The klangd this window started, if it did.
struct Daemon(Option<Child>);

impl Served for Daemon {
    /// Waits, so the queue is written before this process ends. Never kills.
    fn wait(self: Box<Self>) {
        let Some(mut child) = self.0 else {
            return;
        };
        let until = Instant::now() + END_WAIT;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(RETRY);
        }
    }
}

pub(crate) fn meet() -> Meeting {
    let world = match std::env::args().any(|arg| arg == DEMO_SWITCH) {
        true => World::Demo,
        false => World::Person,
    };
    let reached = klang_wire::socket(world).and_then(|socket| {
        let service = std::env::current_exe()?.with_file_name(SERVICE);
        reach(&socket, &service, world)
    });
    let link = match reached {
        Ok(Reached::Link(link)) => *link,
        Ok(Reached::Taken) => return Meeting::Taken,
        Err(why) => {
            log::error!("no service: {why}");
            Link::dead(&why.to_string())
        }
    };
    MET.set(Some(link));
    Meeting::Served
}

/// Connects to the service at `socket`, starting `service` if nobody is there.
fn reach(socket: &Path, service: &Path, world: World) -> io::Result<Reached> {
    let mut started: Option<Child> = None;
    let until = Instant::now() + CONNECT_WAIT;
    loop {
        match UnixStream::connect(socket) {
            Ok(stream) => match greet(&stream)? {
                Greeting::Welcome(lines) => {
                    let link = Link::welcomed(stream, lines, Daemon(started))?;
                    return Ok(Reached::Link(Box::new(link)));
                }
                Greeting::Taken => return Ok(Reached::Taken),
                Greeting::Ended => {}
            },
            Err(why) if nobody_there(&why) => {
                if started.is_none() {
                    started = Some(start(service, world)?);
                }
            }
            Err(why) => return Err(why),
        }

        started = still_there(started)?;
        if Instant::now() >= until {
            return Err(io::Error::other(format!("{SERVICE} did not answer")));
        }
        std::thread::sleep(RETRY);
    }
}

/// The klangd this window started, unless it left the place to another: should that one end
/// now, one has to be started again. One that failed is the error.
fn still_there(started: Option<Child>) -> io::Result<Option<Child>> {
    let Some(mut child) = started else {
        return Ok(None);
    };
    match child.try_wait()? {
        None => Ok(Some(child)),
        Some(status) if status.success() => Ok(None),
        Some(status) => Err(io::Error::other(ended(status))),
    }
}

/// Why there is no service, for the person: klangd's own words are in the log only.
fn ended(status: ExitStatus) -> String {
    if status.code() == Some(BUSY_EXIT.into()) {
        return "the one before is still ending; is the key store waiting for you?".into();
    }
    format!("{SERVICE} ended with {status}; the log says why")
}

fn nobody_there(why: &io::Error) -> bool {
    matches!(
        why.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

/// Starts klangd in a process group of its own: Ctrl+C in the terminal reaches the window,
/// and the service ends with that.
fn start(service: &Path, world: World) -> io::Result<Child> {
    let mut command = Command::new(service);
    if world == World::Demo {
        command.arg(DEMO_SWITCH);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .process_group(0)
        .spawn()
        .map_err(|why| {
            let path = service.display();
            io::Error::new(why.kind(), format!("{path} does not start: {why}"))
        })
}

fn greet(stream: &UnixStream) -> io::Result<Greeting> {
    stream.set_read_timeout(Some(OPENING_WAIT))?;
    let mut lines = Lines::new(stream.try_clone()?);
    let greeting = match lines.read::<ToWindow>() {
        Ok(Some(ToWindow::Welcome)) => Greeting::Welcome(lines),
        Ok(Some(ToWindow::Taken)) => Greeting::Taken,
        Ok(None) | Err(FrameError::Cut | FrameError::Io(io::ErrorKind::ConnectionReset)) => {
            Greeting::Ended
        }
        // Never quoted: it may be anything.
        Ok(Some(_)) => return Err(io::Error::other("the socket does not greet as klang does")),
        Err(why) => return Err(io::Error::other(why)),
    };
    stream.set_read_timeout(None)?;
    Ok(greeting)
}

/// The link `meet` left for this window.
pub(super) fn open() -> Link {
    MET.take()
        .unwrap_or_else(|| Link::dead("it was not looked for"))
}

/// The settings as they are when the window opens: QML reads them at once.
pub(super) fn settings(link: &mut Link) -> String {
    match link.ask_within(Query::Settings, OPENING_WAIT) {
        Some(Reply::Json(json)) => json.text().to_string(),
        _ => "{}".to_string(),
    }
}
