//! The socket in front of the service: one instance, one window at a time.
//!
//! ```text
//!   lock ─▶ bind ─▶ accept ──┐
//!                 signals ───┼─▶ host ─▶ remove the socket ─▶ the window's end ─▶ the core's
//!   the window's answers ────┘
//! ```

use std::collections::VecDeque;
use std::fs::{File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use klang_wire::{ToWindow, World, send};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::service::{Seat, Seated, Service};

/// Socket and lock: the user only.
const OWNER_MODE: u32 = 0o600;
/// How long to wait for another klangd to end: it may still write its queue.
const LOCK_WAIT: Duration = Duration::from_secs(15);
const LOCK_RETRY: Duration = Duration::from_millis(50);
/// Without a window by then, nobody is coming.
const FIRST_WINDOW_WAIT: Duration = Duration::from_secs(30);
/// For the open window to say that it has come to the front.
const RAISE_WAIT: Duration = Duration::from_secs(5);

enum Event {
    Arrived(UnixStream),
    /// The window that is served.
    Seated(Seated),
    Signal,
}

/// `klangd`: serves a window on the socket until that window leaves, none comes, or a signal
/// asks for the end. Returns once the core is gone.
pub fn listen(world: World) -> io::Result<()> {
    let socket = klang_wire::socket(world)?;
    // Held until the process ends.
    let Some(_lock) = lock(&socket)? else {
        log::info!("klang's service runs already on {}", socket.display());
        return Ok(());
    };

    let (events, heard) = channel();
    watch_signals(events.clone())?;
    let listener = bind(&socket)?;
    let service = crate::serve()?;
    accept(listener, events.clone())?;

    let window = host(&service, &heard, &events);

    // No more windows: who is not welcomed yet sees the end of its stream and tries again.
    drop(heard);
    if let Err(why) = std::fs::remove_file(&socket) {
        log::warn!("removing the socket: {why}");
    }
    if let Some(window) = window {
        window.hang_up();
    }
    service
        .close()
        .join()
        .map_err(|_| io::Error::other("the service stopped with a fault"))
}

/// The lock file beside the socket, held by the one klangd of that socket. Never deleted.
/// None if that one serves: one on its way out has removed the socket, and is waited for.
fn lock(socket: &Path) -> io::Result<Option<File>> {
    let mut path = socket.as_os_str().to_owned();
    path.push(".lock");
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(OWNER_MODE)
        .open(PathBuf::from(path))?;

    let until = Instant::now() + LOCK_WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(why)) => return Err(why),
            Err(TryLockError::WouldBlock) if socket.exists() => return Ok(None),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(LOCK_RETRY);
            }
            Err(TryLockError::WouldBlock) => {
                let why = format!("another klangd does not end on {}", socket.display());
                return Err(io::Error::new(io::ErrorKind::ResourceBusy, why));
            }
        }
    }
}

/// Only with the lock held: a socket found there belongs to a klangd that is gone.
fn bind(socket: &Path) -> io::Result<UnixListener> {
    let stale = std::fs::symlink_metadata(socket).is_ok_and(|found| found.file_type().is_socket());
    if stale {
        std::fs::remove_file(socket)?;
    }
    let listener = UnixListener::bind(socket)?;
    std::fs::set_permissions(socket, Permissions::from_mode(OWNER_MODE))?;
    Ok(listener)
}

fn watch_signals(events: Sender<Event>) -> io::Result<()> {
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP])?;
    std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            for _ in signals.forever() {
                if events.send(Event::Signal).is_err() {
                    return;
                }
            }
        })?;
    Ok(())
}

fn accept(listener: UnixListener, events: Sender<Event>) -> io::Result<()> {
    std::thread::Builder::new()
        .name("accept".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let stream = match stream {
                    Ok(stream) => stream,
                    Err(why) => {
                        log::warn!("accepting a window: {why}");
                        std::thread::sleep(LOCK_RETRY);
                        continue;
                    }
                };
                // Nobody hears any more: the stream is dropped, which ends it.
                let _ = events.send(Event::Arrived(stream));
            }
        })?;
    Ok(())
}

/// Seats the first window and turns further ones away, until the end is due. The window
/// that is still seated, if any.
fn host(service: &Service, heard: &Receiver<Event>, events: &Sender<Event>) -> Option<Seat> {
    let mut window: Option<Seat> = None;
    // Windows that came while one is seated, and until when that one may answer. It may be
    // closing: then it says nothing, their streams end with this loop, and they try again.
    let mut waiting: VecDeque<(UnixStream, Instant)> = VecDeque::new();
    let first_by = Instant::now() + FIRST_WINDOW_WAIT;
    loop {
        let until = match (&window, waiting.front()) {
            (None, _) => Some(first_by),
            (Some(_), next) => next.map(|(_, until)| *until),
        };
        let wait = until.map_or(Duration::MAX, |until| {
            until.saturating_duration_since(Instant::now())
        });
        match heard.recv_timeout(wait) {
            Ok(Event::Arrived(stream)) => match &window {
                Some(served) => {
                    waiting.push_back((stream, Instant::now() + RAISE_WAIT));
                    served.raise();
                }
                None => window = seat(service, stream, events.clone()),
            },
            Ok(Event::Seated(Seated::Raised)) => {
                waiting.drain(..).for_each(|(stream, _)| turn_away(stream));
            }
            Ok(Event::Seated(Seated::Left)) => return None,
            Ok(Event::Signal) => return window,
            Err(RecvTimeoutError::Timeout) => match waiting.pop_front() {
                // The open window hangs, but it is there.
                Some((stream, _)) => turn_away(stream),
                None => {
                    log::info!("no window came");
                    return window;
                }
            },
            // Not while `events` is held.
            Err(RecvTimeoutError::Disconnected) => return window,
        }
    }
}

fn seat(service: &Service, stream: UnixStream, events: Sender<Event>) -> Option<Seat> {
    let tell = move |what| {
        // Fails only if the service is ending anyway.
        let _ = events.send(Event::Seated(what));
    };
    service
        .seat(stream, tell)
        .inspect_err(|why| log::warn!("a window's stream: {why}"))
        .ok()
}

/// Another window is open: this one is told so.
fn turn_away(mut stream: UnixStream) {
    if let Err(why) = send(&mut stream, &ToWindow::Taken) {
        log::warn!("the second window's stream: {why}");
    }
}
