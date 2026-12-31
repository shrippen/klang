//! The socket in front of the service: one instance. Who is served and when it ends is
//! `host.rs`.
//!
//! ```text
//!   lock ─▶ bind ─▶ accept ──┐
//!                 signals ───┴─▶ host ─▶ remove the socket ─▶ the window's end ─▶ the core's
//! ```
//!
//! A klangd that ends for a new build leaves a note (`note.rs`), before it lets the lock go.

use std::fs::{File, Permissions, TryLockError};
use std::io;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use klang_wire::World;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::host::{End, Event, host};
use crate::note;
use crate::program::Program;

/// Beside the socket.
const LOCK_ENDING: &str = ".lock";
const NOTE_ENDING: &str = ".next";
/// Socket and lock: the user only.
const OWNER_MODE: u32 = 0o600;
/// How long to wait for another klangd to end: it may still write its queue.
const LOCK_WAIT: Duration = Duration::from_secs(15);
const LOCK_RETRY: Duration = Duration::from_millis(50);

/// `klangd`: serves windows on the socket until `host` or a signal ends it. Returns once the
/// core is gone.
pub fn listen(world: World) -> io::Result<()> {
    // First: a build may write another one at any time.
    let program = Program::running();
    let socket = klang_wire::socket(world)?;
    // Held until the process ends.
    let Some(_lock) = lock(&socket)? else {
        log::info!("klang's service runs already on {}", socket.display());
        return Ok(());
    };

    let note_file = beside(&socket, NOTE_ENDING);
    let note = note::take(&note_file);

    let (events, heard) = channel();
    watch_signals(events.clone())?;
    let listener = bind(&socket)?;
    let teller = events.clone();
    let service = crate::serve(note, move |notice| {
        // Fails only once nobody hosts any more.
        let _ = teller.send(Event::Told(notice));
    })?;
    accept(listener, events.clone())?;

    let (window, end) = host(&service, &heard, &events, world, program);

    // No more windows: who is not welcomed yet sees the end of its stream and tries again.
    drop(heard);
    if let Err(why) = std::fs::remove_file(&socket) {
        log::warn!("removing the socket: {why}");
    }
    if let Some(window) = window {
        window.hang_up();
    }
    if end == End::Replaced {
        service.leave_note(note_file);
    }
    service
        .close()
        .join()
        .map_err(|_| io::Error::other("the service stopped with a fault"))
}

fn beside(socket: &Path, ending: &str) -> PathBuf {
    let mut path = socket.as_os_str().to_owned();
    path.push(ending);
    PathBuf::from(path)
}

/// The lock file beside the socket, held by the one klangd of that socket. Never deleted.
/// None if that one serves: one on its way out has removed the socket, and is waited for.
fn lock(socket: &Path) -> io::Result<Option<File>> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(OWNER_MODE)
        .open(beside(socket, LOCK_ENDING))?;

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

#[cfg(test)]
mod tests {
    use super::*;

    // The next klangd, maybe a later version, finds the note and the lock by these names.
    #[test]
    fn the_note_and_the_lock_keep_their_names() {
        let socket = Path::new("/run/user/1/klang/klang.sock");
        let beside = [NOTE_ENDING, LOCK_ENDING].map(|ending| beside(socket, ending));
        let expected = ["klang.sock.next", "klang.sock.lock"];
        assert_eq!(beside, expected.map(|name| socket.with_file_name(name)));
    }
}
