//! The window's way to its service: `klangd` found on the socket or started, then the link.
//!
//! ```text
//!   connect ── nobody there ─▶ start klangd (once) ─▶ connect again ..
//!      │
//!      ├── Welcome ─▶ the link, if it speaks this window's `PROTOCOL`
//!      │      ├─ an older one ─▶ `MakeWay`: it ends with its note; connect again (once)
//!      │      └─ a newer one ──▶ no link: the window says which way out
//!      ├── Taken ───▶ another window is open: this program ends
//!      └── the end of the stream (a klangd on its way out) ─▶ connect again
//! ```

use std::cell::RefCell;
use std::cmp::Ordering;
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use klang_wire::{
    BUSY_EXIT, FrameError, Lines, PROTOCOL, Query, Reply, ToService, ToWindow, World,
};

use crate::link::Link;

#[cfg(test)]
mod tests;

/// The service's program, beside this one.
const SERVICE: &str = "klangd";
const DEMO_SWITCH: &str = "--demo";
/// Only a demo build holds this line; `scripts/check-package.sh` looks for it.
#[cfg(feature = "demo")]
const DEMO_BUILD: &str = "klang: a demo build";
/// Said when the service speaks another protocol; `TroubleMessage.qml` words both in German.
const NEWER_SERVICE: &str = "klang's player is newer than this window. Close the window and \
    start the newly installed klang, or quit klang from its panel symbol (or end the process \
    klangd) and start it again.";
const OLDER_SERVICE: &str = "klang's player is older than this window and cannot be replaced. \
    Quit klang from its panel symbol (or end the process klangd) and start it again; if that \
    does not help, install klang again.";
/// For klangd to take the connection.
const CONNECT_WAIT: Duration = Duration::from_secs(20);
/// The protocol of a greeting this window cannot read: klangd from before protocols sends a
/// bare word.
const UNVERSIONED: u32 = 0;
const RETRY: Duration = Duration::from_millis(50);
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
    /// With its protocol.
    Welcome(u32, Lines<UnixStream>),
    Taken,
    /// It ended before it said anything.
    Ended,
}

/// The person's klang, or the demo's (`--demo`).
pub(super) fn world() -> World {
    match std::env::args().any(|arg| arg == DEMO_SWITCH) {
        true => World::Demo,
        false => World::Person,
    }
}

pub(crate) fn meet() -> Meeting {
    #[cfg(feature = "demo")]
    log::info!("{DEMO_BUILD}");

    let world = world();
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
    // Once: a klangd beside this window that is old itself stays so.
    let mut asked_to_go = false;
    let mut until = Instant::now() + CONNECT_WAIT;
    loop {
        match UnixStream::connect(socket) {
            Ok(stream) => match greet(&stream)? {
                Greeting::Welcome(protocol, lines) => {
                    if let Some(reached) = versioned(stream, lines, protocol, asked_to_go)? {
                        return Ok(reached);
                    }
                    asked_to_go = true;
                    started = None;
                    until = Instant::now() + CONNECT_WAIT;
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

/// What a service of `protocol` is to this window. None: it was older and has made way, so
/// the next one is to be met. `asked_before`: one has been asked to already.
fn versioned(
    stream: UnixStream,
    lines: Lines<UnixStream>,
    protocol: u32,
    asked_before: bool,
) -> io::Result<Option<Reached>> {
    let reached = match protocol.cmp(&PROTOCOL) {
        Ordering::Equal => Reached::Link(Box::new(Link::welcomed(stream, lines)?)),
        Ordering::Less if !asked_before => match make_way(stream, CONNECT_WAIT) {
            Ok(()) => return Ok(None),
            Err(why) => {
                log::warn!("klang's service does not make way: {why}");
                left_out(OLDER_SERVICE)
            }
        },
        Ordering::Less => left_out(OLDER_SERVICE),
        // A window left over from before does not end the newer player.
        Ordering::Greater => left_out(NEWER_SERVICE),
    };
    Ok(Some(reached))
}

/// A window that is not served, and reads `why`.
fn left_out(why: &str) -> Reached {
    Reached::Link(Box::new(Link::silent(why.to_string())))
}

/// Tells a service of an older protocol to end, and waits for the end of its stream: then
/// its socket is gone, and the next klangd finds its note once it has ended.
fn make_way(mut stream: UnixStream, wait: Duration) -> io::Result<()> {
    log::info!("klang's service is older than this window: asking it to make way");
    klang_wire::send(&mut stream, &ToService::MakeWay).map_err(io::Error::other)?;
    // For the whole wait, not for each read: a service that talks on would hold the window.
    let until = Instant::now() + wait;
    let mut unread = [0; 4096];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(left))?;
        match stream.read(&mut unread) {
            Ok(0) => return Ok(()),
            // What it still says is of no use.
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::ConnectionReset => return Ok(()),
            Err(why) => return Err(why),
        }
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

/// Starts klangd in a process group of its own: Ctrl+C in the terminal reaches the window
/// only, and the music plays on as if it had been closed.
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
        Ok(Some(ToWindow::Welcome { protocol })) => Greeting::Welcome(protocol, lines),
        Ok(Some(ToWindow::Taken)) => Greeting::Taken,
        Ok(None) | Err(FrameError::Cut | FrameError::Io(io::ErrorKind::ConnectionReset)) => {
            Greeting::Ended
        }
        // Never quoted: it may be anything.
        Ok(Some(_)) => return Err(io::Error::other("the socket does not greet as klang does")),
        Err(FrameError::Broken { .. }) => Greeting::Welcome(UNVERSIONED, lines),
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
