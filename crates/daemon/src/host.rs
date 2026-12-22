//! When the service runs: which window is served, and when it ends.
//!
//! ```text
//!   window ─┐  Sound  Raise  Quit  Gone          (Notice, the service's thread)
//!   reader ─┼─ Raised  Quit  Left                (Seated, the window's reader)
//!   accept ─┼─ Arrived                 ─▶ host ─▶ the end
//!   signals ┘  Signal                      │
//!                                          └─▶ starts klang-ui (Raise without a window)
//! ```
//!
//! It ends on "Quit", or once no window is open and no song was heard for the linger.

use std::collections::VecDeque;
use std::io;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use klang_wire::{TOKEN_VAR, ToWindow, World, send};

use crate::service::{Notice, Seat, Seated, Service, Sounding};

#[cfg(test)]
mod tests;

/// Silence without a window after which the service ends.
const LINGER: Duration = Duration::from_secs(15 * 60);
/// Seconds in place of `LINGER`; 0: the service ends with its window, playing or not.
const LINGER_VAR: &str = "KLANG_LINGER_S";
/// Without a window by then, nobody is coming.
const FIRST_WINDOW_WAIT: Duration = Duration::from_secs(30);
/// For the open window to answer: that it has come to the front, or by leaving after "Quit".
const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// The window's program, beside this one.
const WINDOW_PROGRAM: &str = "klang-ui";
const DEMO_SWITCH: &str = "--demo";

pub(crate) enum Event {
    Arrived(UnixStream),
    /// The window that is served.
    Seated(Seated),
    /// The service's thread.
    Told(Notice),
    Signal,
}

/// The linger this run asks for.
fn linger() -> Duration {
    match std::env::var_os(LINGER_VAR) {
        Some(set) => seconds(&set.to_string_lossy()),
        None => LINGER,
    }
}

fn seconds(set: &str) -> Duration {
    set.parse().map(Duration::from_secs).unwrap_or_else(|_| {
        log::warn!("{LINGER_VAR} is no number of seconds: {set}");
        LINGER
    })
}

/// What has become of the windows.
#[derive(Clone, Copy)]
enum Visit {
    /// None yet, since then.
    Never(Instant),
    Open,
    Left(Instant),
}

/// When the service ends on its own. Every instant is given, so a test can make them up.
struct Clock {
    linger: Duration,
    visit: Visit,
    /// None while a song is heard.
    silent: Option<Instant>,
}

impl Clock {
    fn new(linger: Duration, now: Instant) -> Clock {
        Clock {
            linger,
            visit: Visit::Never(now),
            silent: Some(now),
        }
    }

    fn came(&mut self) {
        self.visit = Visit::Open;
    }

    fn left(&mut self, now: Instant) {
        self.visit = Visit::Left(now);
    }

    fn sound(&mut self, sounding: Sounding, now: Instant) {
        self.silent = match sounding {
            Sounding::On => None,
            Sounding::Off => Some(now),
        };
    }

    /// None: not as things are.
    fn end(&self) -> Option<Instant> {
        match self.visit {
            Visit::Never(since) => since.checked_add(FIRST_WINDOW_WAIT),
            Visit::Open => None,
            Visit::Left(at) if self.linger.is_zero() => Some(at),
            // From the later of the two.
            Visit::Left(at) => at.max(self.silent?).checked_add(self.linger),
        }
    }
}

/// Whether the host goes on.
#[derive(PartialEq)]
enum Next {
    Serve,
    End,
}

struct Host<'a> {
    service: &'a Service,
    events: &'a Sender<Event>,
    world: World,
    window: Option<Seat>,
    /// Windows that came while one is seated, and until when that one may answer. It may be
    /// closing: then it says nothing, leaves, and the first of them takes its place.
    waiting: VecDeque<(UnixStream, Instant)>,
    clock: Clock,
    /// "Quit" with a window open: by when it must be gone.
    quitting: Option<Instant>,
}

/// Seats one window after another until the end is due. The window that is still seated, if
/// any.
pub(crate) fn host(
    service: &Service,
    heard: &Receiver<Event>,
    events: &Sender<Event>,
    world: World,
) -> Option<Seat> {
    let mut host = Host {
        service,
        events,
        world,
        window: None,
        waiting: VecDeque::new(),
        clock: Clock::new(linger(), Instant::now()),
        quitting: None,
    };
    while host.step(heard) == Next::Serve {}
    host.window
}

impl Host<'_> {
    /// Waits for the next event or deadline.
    fn step(&mut self, heard: &Receiver<Event>) -> Next {
        let wait = self.deadline().map_or(Duration::MAX, |until| {
            until.saturating_duration_since(Instant::now())
        });
        match heard.recv_timeout(wait) {
            Ok(Event::Arrived(stream)) => self.arrived(stream),
            Ok(Event::Seated(what)) => return self.seated(what),
            Ok(Event::Told(notice)) => return self.told(notice),
            Ok(Event::Signal) => return Next::End,
            Err(RecvTimeoutError::Timeout) => return self.due(),
            // Not while `events` is held.
            Err(RecvTimeoutError::Disconnected) => return Next::End,
        }
        Next::Serve
    }

    fn deadline(&self) -> Option<Instant> {
        if self.quitting.is_some() {
            return self.quitting;
        }
        match self.window {
            Some(_) => self.waiting.front().map(|(_, until)| *until),
            None => self.clock.end(),
        }
    }

    fn due(&mut self) -> Next {
        if self.quitting.is_some() {
            return Next::End;
        }
        if self.window.is_none() {
            log::info!("no window and nothing to hear: the service ends");
            return Next::End;
        }
        // The open window hangs, but it is there.
        if let Some((stream, _)) = self.waiting.pop_front() {
            turn_away(stream);
        }
        Next::Serve
    }

    fn arrived(&mut self, stream: UnixStream) {
        // On the way out: left waiting, so its stream ends and it starts a klangd anew.
        if self.quitting.is_some() {
            return self.waiting.push_back((stream, Instant::now()));
        }
        let Some(served) = &self.window else {
            return self.seat(stream);
        };
        self.waiting
            .push_back((stream, Instant::now() + ANSWER_WAIT));
        served.raise();
    }

    fn seated(&mut self, what: Seated) -> Next {
        match what {
            Seated::Raised if self.quitting.is_none() => {
                let waiting = self.waiting.drain(..);
                waiting.for_each(|(stream, _)| turn_away(stream));
            }
            Seated::Raised => {}
            Seated::Quit => return self.quit(),
            Seated::Left => return self.left(),
        }
        Next::Serve
    }

    fn told(&mut self, notice: Notice) -> Next {
        match notice {
            Notice::Sound(sounding) => self.clock.sound(sounding, Instant::now()),
            Notice::Raise(token) if self.window.is_none() => start_window(self.world, token),
            Notice::Raise(_) => {}
            Notice::Quit => return self.quit(),
            Notice::Gone => return Next::End,
        }
        Next::Serve
    }

    /// The window that is open has been told to close.
    fn quit(&mut self) -> Next {
        if self.window.is_none() {
            return Next::End;
        }
        self.quitting.get_or_insert(Instant::now() + ANSWER_WAIT);
        Next::Serve
    }

    /// The window is gone: the first one waiting takes its place.
    fn left(&mut self) -> Next {
        self.window = None;
        if self.quitting.is_some() {
            return Next::End;
        }
        self.clock.left(Instant::now());
        while self.window.is_none() {
            let Some((stream, _)) = self.waiting.pop_front() else {
                return Next::Serve;
            };
            self.seat(stream);
        }

        // Those still waiting now wait for this one.
        let until = Instant::now() + ANSWER_WAIT;
        self.waiting.iter_mut().for_each(|(_, by)| *by = until);
        if let Some(served) = self.window.as_ref().filter(|_| !self.waiting.is_empty()) {
            served.raise();
        }
        Next::Serve
    }

    fn seat(&mut self, stream: UnixStream) {
        let events = self.events.clone();
        let tell = move |what| {
            // Fails only if the service is ending anyway.
            let _ = events.send(Event::Seated(what));
        };
        self.window = self
            .service
            .seat(stream, tell)
            .inspect_err(|why| log::warn!("a window's stream: {why}"))
            .ok();
        if self.window.is_some() {
            self.clock.came();
        }
    }
}

/// Another window is open: this one is told so.
fn turn_away(mut stream: UnixStream) {
    if let Err(why) = send(&mut stream, &ToWindow::Taken) {
        log::warn!("the second window's stream: {why}");
    }
}

/// The window's arguments, and the activation token in its environment: the one of this
/// click, never an older one klangd inherited.
fn window_command(mut command: Command, world: World, token: Option<String>) -> Command {
    if world == World::Demo {
        command.arg(DEMO_SWITCH);
    }
    match token {
        Some(token) => command.env(TOKEN_VAR, token),
        None => command.env_remove(TOKEN_VAR),
    };
    command
}

/// Starts the window's program in a process group of its own. Two at once do no harm: the
/// second is told it is taken.
fn start_window(world: World, token: Option<String>) {
    if let Err(why) = spawn_window(world, token) {
        log::error!("{WINDOW_PROGRAM} does not start: {why}");
    }
}

fn spawn_window(world: World, token: Option<String>) -> io::Result<()> {
    let program = std::env::current_exe()?.with_file_name(WINDOW_PROGRAM);
    let mut child = window_command(Command::new(program), world, token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .process_group(0)
        .spawn()?;

    // Waited for, so no zombie stays.
    std::thread::Builder::new()
        .name("window".into())
        .spawn(move || {
            if let Err(why) = child.wait() {
                log::warn!("waiting for {WINDOW_PROGRAM}: {why}");
            }
        })?;
    Ok(())
}
