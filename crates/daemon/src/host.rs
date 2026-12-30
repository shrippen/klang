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
//! It ends on "Quit", or once no window is open and no song was heard for the linger. It
//! also ends for a new build: a window that comes while none is open, after klangd's program
//! file changed, is not welcomed; its stream ends and it starts the new one. A welcomed
//! window of a newer protocol asks it to make way, and it ends the same way.

use std::collections::VecDeque;
use std::io;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use klang_wire::{Show, TOKEN_VAR, ToWindow, World, send};

use crate::program::Program;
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
/// The window program as the miniplayer, and where the click that asks for it was.
const MINI_SWITCH: &str = "--mini";
const AT_SWITCH: &str = "--at";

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

/// Why the host is done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum End {
    /// Nothing is left to do.
    Done,
    /// A new build takes this one's place.
    Replaced,
}

/// Whether the host goes on.
#[derive(Debug, PartialEq)]
enum Next {
    Serve,
    End(End),
}

struct Host<'a> {
    service: &'a Service,
    events: &'a Sender<Event>,
    /// Starts the window's program, with the activation token and the form asked for.
    start: Box<dyn Fn(Option<String>, Show) + 'a>,
    /// klangd's own; none: it is never taken for replaced.
    program: Option<Program>,
    /// The open window was asked for, with this token, and has not said it came.
    asked: Option<(Option<String>, Show, Instant)>,
    window: Option<Seat>,
    /// Since when a started window's program is on its way.
    starting: Option<Instant>,
    /// Windows that came while one is seated, and until when that one may answer. It may be
    /// closing: then it says nothing, leaves, and the first of them takes its place.
    waiting: VecDeque<(UnixStream, Instant)>,
    clock: Clock,
    /// "Quit" with a window open: by when it must be gone.
    quitting: Option<Instant>,
}

/// Seats one window after another until the end is due. The window that is still seated, if
/// any, and why it ended.
pub(crate) fn host(
    service: &Service,
    heard: &Receiver<Event>,
    events: &Sender<Event>,
    world: World,
    program: Option<Program>,
) -> (Option<Seat>, End) {
    let start = move |token, show| start_window(world, token, show);
    let mut host = Host::new(service, events, program, Box::new(start));
    loop {
        if let Next::End(end) = host.step(heard) {
            return (host.window, end);
        }
    }
}

impl<'a> Host<'a> {
    fn new(
        service: &'a Service,
        events: &'a Sender<Event>,
        program: Option<Program>,
        start: Box<dyn Fn(Option<String>, Show) + 'a>,
    ) -> Host<'a> {
        Host {
            service,
            events,
            start,
            program,
            asked: None,
            window: None,
            starting: None,
            waiting: VecDeque::new(),
            clock: Clock::new(linger(), Instant::now()),
            quitting: None,
        }
    }

    /// Waits for the next event or deadline.
    fn step(&mut self, heard: &Receiver<Event>) -> Next {
        let wait = self.deadline().map_or(Duration::MAX, |until| {
            until.saturating_duration_since(Instant::now())
        });
        match heard.recv_timeout(wait) {
            Ok(Event::Arrived(stream)) => self.arrived(stream),
            Ok(Event::Seated(what)) => self.seated(what),
            Ok(Event::Told(notice)) => self.told(notice),
            Ok(Event::Signal) => Next::End(End::Done),
            Err(RecvTimeoutError::Timeout) => self.due(),
            // Not while `events` is held.
            Err(RecvTimeoutError::Disconnected) => Next::End(End::Done),
        }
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
            return Next::End(End::Done);
        }
        if self.window.is_none() {
            log::info!("no window and nothing to hear: the service ends");
            return Next::End(End::Done);
        }
        // The open window hangs, but it is there.
        if let Some((stream, _)) = self.waiting.pop_front() {
            turn_away(stream);
        }
        Next::Serve
    }

    fn arrived(&mut self, stream: UnixStream) -> Next {
        // On the way out: left waiting, so its stream ends and it starts a klangd anew.
        if self.quitting.is_some() {
            self.waiting.push_back((stream, Instant::now()));
            return Next::Serve;
        }
        let Some(served) = &self.window else {
            // Dropped without a welcome: it tries again, and starts the new klangd.
            if self.replaced() {
                return Next::End(End::Replaced);
            }
            self.seat(stream);
            return Next::Serve;
        };
        self.waiting
            .push_back((stream, Instant::now() + ANSWER_WAIT));
        served.raise();
        Next::Serve
    }

    /// Asked only while no window is seated.
    fn replaced(&self) -> bool {
        let replaced = self.program.as_ref().is_some_and(Program::changed);
        if replaced {
            log::info!("klangd was built anew: the service ends for the new one");
        }
        replaced
    }

    fn seated(&mut self, what: Seated) -> Next {
        if let Seated::Raised = what {
            self.asked = None;
        }
        match what {
            Seated::Raised if self.quitting.is_none() => {
                let waiting = self.waiting.drain(..);
                waiting.for_each(|(stream, _)| turn_away(stream));
            }
            Seated::Raised => {}
            Seated::MakeWay if self.quitting.is_none() => {
                log::info!("a window of a newer protocol: the service ends for the new one");
                return Next::End(End::Replaced);
            }
            Seated::MakeWay => {}
            Seated::Quit => return self.quit(),
            Seated::Left => return self.left(),
        }
        Next::Serve
    }

    fn told(&mut self, notice: Notice) -> Next {
        match notice {
            Notice::Sound(sounding) => self.clock.sound(sounding, Instant::now()),
            Notice::Raise(token, show) if self.window.is_none() => self.start_once(token, show),
            Notice::Raise(token, show) => self.asked = Some((token, show, Instant::now())),
            Notice::Quit => return self.quit(),
            Notice::Gone => return Next::End(End::Done),
        }
        Next::Serve
    }

    /// The window that is open has been told to close.
    fn quit(&mut self) -> Next {
        if self.window.is_none() {
            return Next::End(End::Done);
        }
        self.quitting.get_or_insert(Instant::now() + ANSWER_WAIT);
        Next::Serve
    }

    /// The window is gone: the first one waiting takes its place.
    fn left(&mut self) -> Next {
        self.window = None;
        if self.quitting.is_some() {
            return Next::End(End::Done);
        }
        self.clock.left(Instant::now());
        let asked = self.asked.take();
        if !self.waiting.is_empty() && self.replaced() {
            return Next::End(End::Replaced);
        }
        while self.window.is_none() {
            let Some((stream, _)) = self.waiting.pop_front() else {
                self.start_owed(asked);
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

    /// A click while the window was closing, which it never answered: another one is started.
    fn start_owed(&mut self, asked: Option<(Option<String>, Show, Instant)>) {
        if let Some((token, show, at)) = asked
            && at.elapsed() < ANSWER_WAIT
        {
            self.start_once(token, show);
        }
    }

    /// No second miniplayer while a window is on its way: the one that comes second asks the
    /// first to become the big one.
    fn start_once(&mut self, token: Option<String>, show: Show) {
        let coming = self
            .starting
            .is_some_and(|since| since.elapsed() < ANSWER_WAIT);
        if coming && matches!(show, Show::Mini { .. }) {
            return;
        }
        self.starting = Some(Instant::now());
        (self.start)(token, show);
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
            self.starting = None;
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
fn window_command(
    mut command: Command,
    world: World,
    token: Option<String>,
    show: Show,
) -> Command {
    if world == World::Demo {
        command.arg(DEMO_SWITCH);
    }
    if let Show::Mini { at } = show {
        command.arg(MINI_SWITCH);
        if at.is_some() {
            command.args([AT_SWITCH, &show.at()]);
        }
    }
    match token {
        Some(token) => command.env(TOKEN_VAR, token),
        None => command.env_remove(TOKEN_VAR),
    };
    command
}

/// Starts the window's program in a process group of its own. Two at once do no harm: the
/// second is told it is taken.
fn start_window(world: World, token: Option<String>, show: Show) {
    if let Err(why) = spawn_window(world, token, show) {
        log::error!("{WINDOW_PROGRAM} does not start: {why}");
    }
}

fn spawn_window(world: World, token: Option<String>, show: Show) -> io::Result<()> {
    let program = std::env::current_exe()?.with_file_name(WINDOW_PROGRAM);
    let mut child = window_command(Command::new(program), world, token, show)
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
