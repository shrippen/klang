//! Which output lies behind the system's default device. ALSA calls it `default` whatever
//! the sound server plays on, so the server is asked, by way of `pactl`.
//!
//! ```text
//!  pactl subscribe ─ a change ─▶ wait for quiet ─▶ get-default-sink, list sinks ─▶ news
//!        └─ ends (server restarted): again after 1 s, 2 s, 4 s … 30 s
//! ```
//! A thread of its own; nothing here touches what is rendered.

use std::io::{self, BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use serde_json::Value;

/// Changes come in bursts: asked once they are this old.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a subscription that ended is waited with, doubling up to the longest.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// What `subscribe` says of the things the default output may change with.
const CHANGES: [&str; 3] = [" on server", " on sink #", " on card #"];

/// One output of the sound server, with the port in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sink {
    /// `sink:<name>` or `sink:<name>:<port>`: the same after a restart.
    pub key: String,
    /// As a person reads it.
    pub name: String,
}

/// What is known of the default output.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SinkNews {
    /// No answer yet.
    #[default]
    Pending,
    /// There is no asking: no `pactl`, or no server it can ask.
    Unknown,
    Known(Sink),
}

enum Note {
    Changed,
    Ended,
    Stop,
}

/// The `subscribe` running; once stopped none is started.
#[derive(Default)]
struct Subscription {
    stopped: bool,
    child: Option<Child>,
}

impl Subscription {
    fn end(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Clone, Default)]
struct Shared {
    news: Arc<Mutex<SinkNews>>,
    subscription: Arc<Mutex<Subscription>>,
}

impl Shared {
    fn tell(&self, news: SinkNews) {
        *self.news.lock().unwrap_or_else(PoisonError::into_inner) = news;
    }

    /// Starts `program subscribe`, its changes sent to `notes`.
    fn subscribe(&self, program: &str, notes: &Sender<Note>) -> io::Result<()> {
        let mut held = self
            .subscription
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if held.stopped {
            return Ok(());
        }
        held.end();
        let mut child = listener(program)?;
        let said = child.stdout.take();
        held.child = Some(child);

        let notes = notes.clone();
        std::thread::Builder::new()
            .name("klang-sinks-read".into())
            .spawn(move || read(said, &notes))?;
        Ok(())
    }
}

/// Watches the default output until dropped.
pub struct SinkWatch {
    shared: Shared,
    notes: Sender<Note>,
}

impl SinkWatch {
    /// `program` is `pactl`, or what stands in for it in a test.
    pub fn start(program: &str) -> SinkWatch {
        let (notes, heard) = crossbeam_channel::unbounded();
        let shared = Shared::default();
        let (theirs, send, program) = (shared.clone(), notes.clone(), program.to_string());
        let thread = std::thread::Builder::new()
            .name("klang-sinks".into())
            .spawn(move || watch(&program, &theirs, &send, &heard));
        if let Err(why) = thread {
            log::warn!("default output: {why}");
            shared.tell(SinkNews::Unknown);
        }
        SinkWatch { shared, notes }
    }

    pub fn news(&self) -> SinkNews {
        let news = self.shared.news.lock();
        news.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Drop for SinkWatch {
    fn drop(&mut self) {
        let mut held = self
            .shared
            .subscription
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        held.stopped = true;
        held.end();
        let _ = self.notes.send(Note::Stop);
    }
}

/// The thread: asks at the start and after each change, until stopped. Where the first
/// question fails there is no asking here, and it ends.
fn watch(program: &str, shared: &Shared, notes: &Sender<Note>, heard: &Receiver<Note>) {
    let mut wait = FIRST_WAIT;
    let mut answered = false;
    loop {
        // Subscribed before the question: no change falls between them.
        let subscribed = shared.subscribe(program, notes);
        match subscribed.and_then(|()| ask(program)) {
            Ok(sink) => {
                answered = true;
                shared.tell(SinkNews::Known(sink));
            }
            Err(why) if !answered => {
                log::warn!("default output unknown, {program}: {why}");
                shared.tell(SinkNews::Unknown);
                return shared
                    .subscription
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .end();
            }
            Err(why) => log::debug!("default output, {program}: {why}"),
        }

        if follow(program, shared, heard, &mut wait) == Flow::Stop {
            return;
        }
        // The server may be restarting.
        if let Ok(Note::Stop) | Err(RecvTimeoutError::Disconnected) = heard.recv_timeout(wait) {
            return;
        }
        wait = (wait * 2).min(LONGEST_WAIT);
    }
}

#[derive(PartialEq)]
enum Flow {
    Again,
    Stop,
}

/// Asks after each burst of changes until the subscription ends.
fn follow(program: &str, shared: &Shared, heard: &Receiver<Note>, wait: &mut Duration) -> Flow {
    loop {
        match heard.recv() {
            Ok(Note::Changed) => {}
            Ok(Note::Ended) => return Flow::Again,
            Ok(Note::Stop) | Err(_) => return Flow::Stop,
        }
        // It talks: the next end is a new one.
        *wait = FIRST_WAIT;

        std::thread::sleep(SETTLE);
        let mut ended = false;
        for note in heard.try_iter() {
            match note {
                Note::Changed => {}
                Note::Ended => ended = true,
                Note::Stop => return Flow::Stop,
            }
        }

        match ask(program) {
            Ok(sink) => shared.tell(SinkNews::Known(sink)),
            Err(why) => log::debug!("default output, {program}: {why}"),
        }
        if ended {
            return Flow::Again;
        }
    }
}

fn read(said: Option<ChildStdout>, notes: &Sender<Note>) {
    let lines = said.into_iter().flat_map(|out| BufReader::new(out).lines());
    for line in lines.map_while(Result::ok) {
        if CHANGES.iter().any(|change| line.contains(change)) {
            let _ = notes.send(Note::Changed);
        }
    }
    let _ = notes.send(Note::Ended);
}

/// `program subscribe`. By way of `setpriv`, where there is one, it ends with this thread,
/// also when the process crashes; without it at the next change, on the closed pipe.
fn listener(program: &str) -> io::Result<Child> {
    let spawn = |command: &mut Command| {
        command
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    };
    let mut bound = Command::new("setpriv");
    bound.args(["--pdeathsig", "KILL", "--", program, "subscribe"]);
    match spawn(&mut bound) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => {
            spawn(Command::new(program).arg("subscribe"))
        }
        started => started,
    }
}

/// What `program` prints for `args`.
fn run(program: &str, args: &[&str]) -> io::Result<String> {
    let done = Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    if !done.status.success() {
        return Err(io::Error::other(format!("{args:?}: {}", done.status)));
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

fn ask(program: &str) -> io::Result<Sink> {
    let default = run(program, &["get-default-sink"])?;
    let sinks = run(program, &["--format=json", "list", "sinks"])?;
    sink_of(default.trim(), &sinks)
        .ok_or_else(|| io::Error::other("the default sink is not listed"))
}

/// The sink called `name` in `pactl`'s list; fields it leaves out are done without.
fn sink_of(name: &str, list: &str) -> Option<Sink> {
    let list: Value = serde_json::from_str(list).ok()?;
    let named = |of: &Value, name: &str| of["name"].as_str() == Some(name);
    let sink = list.as_array()?.iter().find(|sink| named(sink, name))?;
    let described = sink["description"].as_str().unwrap_or(name);

    let Some(port) = sink["active_port"].as_str() else {
        return Some(Sink {
            key: format!("sink:{name}"),
            name: described.to_string(),
        });
    };
    let ports = sink["ports"].as_array();
    let plug = ports
        .and_then(|ports| ports.iter().find(|one| named(one, port)))
        .and_then(|one| one["description"].as_str())
        .unwrap_or(port);
    Some(Sink {
        key: format!("sink:{name}:{port}"),
        name: format!("{described} – {plug}"),
    })
}

#[cfg(test)]
mod tests;
