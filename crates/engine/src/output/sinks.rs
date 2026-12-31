//! Which output lies behind the system's default device. ALSA calls it `default` whatever
//! the sound server plays on, so the server is asked, by way of `pactl`.
//!
//! ```text
//!  pactl subscribe ─ a change ─▶ wait for quiet ─▶ get-default-sink, list sinks ─▶ news
//!        └─ ends (server restarted): again after 1 s, 2 s, 4 s … 30 s
//!  a question that fails or hangs (3 s): nothing is known; again after 1 s, 2 s … 30 s
//!  `subscribe` does not start: again after the same waits, asking each time
//! ```
//! A thread of its own; nothing here touches what is rendered.

use std::io::{self, BufRead, BufReader, Read};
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
/// How long one question may take.
const QUERY_LIMIT: Duration = Duration::from_secs(3);
/// Failures in a row, never answered, after which there is taken to be no server to ask.
const TRIES: u32 = 3;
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
    /// No answer yet, or the last question failed: which it is, is not known.
    #[default]
    Pending,
    /// There is no asking: no `pactl`, or none of the first questions was answered.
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
    /// Starts of `subscribe` that fail, as where the system has no room for one.
    #[cfg(test)]
    refusals: Arc<std::sync::atomic::AtomicU32>,
}

impl Shared {
    fn tell(&self, news: SinkNews) {
        *self.news.lock().unwrap_or_else(PoisonError::into_inner) = news;
    }

    /// Starts `program subscribe`, its changes sent to `notes`.
    fn subscribe(&self, program: &str, notes: &Sender<Note>) -> io::Result<()> {
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::SeqCst;
            let refuse = |left: u32| left.checked_sub(1);
            if self.refusals.try_update(SeqCst, SeqCst, refuse).is_ok() {
                return Err(io::Error::other("refused"));
            }
        }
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
        SinkWatch::with(program, Shared::default())
    }

    fn with(program: &str, shared: Shared) -> SinkWatch {
        let (notes, heard) = crossbeam_channel::unbounded();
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

/// How the questions went so far.
#[derive(Default)]
struct Trials {
    answered: bool,
    /// Failures in a row.
    failed: u32,
}

impl Trials {
    /// What to tell after a failure.
    fn news(&self) -> SinkNews {
        match !self.answered && self.failed >= TRIES {
            true => SinkNews::Unknown,
            false => SinkNews::Pending,
        }
    }

    /// Asks and tells; when to ask again without being told of a change, or `Err` where
    /// there is no `pactl`.
    fn ask(&mut self, program: &str, shared: &Shared) -> Result<Option<Duration>, ()> {
        match ask(program) {
            Ok(sink) => {
                shared.tell(SinkNews::Known(sink));
                *self = Trials {
                    answered: true,
                    failed: 0,
                };
                Ok(None)
            }
            Err(why) if why.kind() == io::ErrorKind::NotFound => {
                log::warn!("default output unknown, {program}: {why}");
                shared.tell(SinkNews::Unknown);
                Err(())
            }
            Err(why) => {
                if self.failed == 0 {
                    log::warn!("default output, {program}: {why}");
                }
                self.failed = self.failed.saturating_add(1);
                shared.tell(self.news());
                Ok(Some(backoff(self.failed)))
            }
        }
    }
}

/// The wait before the next try after `failed` of them: 1 s, 2 s, 4 s … 30 s.
fn backoff(failed: u32) -> Duration {
    let doubled = 1u32 << failed.saturating_sub(1).min(5);
    (FIRST_WAIT * doubled).min(LONGEST_WAIT)
}

/// The thread: asks at the start, after each change and again after a failure, until
/// stopped.
fn watch(program: &str, shared: &Shared, notes: &Sender<Note>, heard: &Receiver<Note>) {
    let mut trials = Trials::default();
    let mut subscribed = false;
    // Starts of `subscribe` that failed in a row.
    let mut refused = 0;
    let mut wait = FIRST_WAIT;
    loop {
        // Subscribed before the question: no change falls between them.
        if !subscribed {
            let started = shared.subscribe(program, notes);
            subscribed = started.is_ok();
            if let Err(why) = started
                && refused == 0
            {
                log::warn!("default output, {program} subscribe: {why}");
            }
            refused = if subscribed { 0 } else { refused + 1 };
        }
        let Ok(mut again) = trials.ask(program, shared) else {
            break;
        };
        // Without a subscription nothing tells of a change: back to try it again.
        if !subscribed {
            let retry = backoff(refused);
            again = Some(again.map_or(retry, |wait| wait.min(retry)));
        }
        match next(heard, again) {
            Next::Ask => {}
            // It talked: the next end is a new one.
            Next::Change => wait = FIRST_WAIT,
            Next::Ended => {
                subscribed = false;
                // The server may be restarting.
                if let Ok(Note::Stop) | Err(RecvTimeoutError::Disconnected) =
                    heard.recv_timeout(wait)
                {
                    return;
                }
                wait = (wait * 2).min(LONGEST_WAIT);
            }
            Next::Stop => return,
        }
    }
    shared
        .subscription
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .end();
}

/// Why the thread goes on.
enum Next {
    /// The time to try again came.
    Ask,
    Change,
    /// The subscription ended.
    Ended,
    Stop,
}

/// Waits for a change, the end of the subscription or `again`; a burst is one change.
fn next(heard: &Receiver<Note>, again: Option<Duration>) -> Next {
    let note = match again {
        Some(wait) => heard.recv_timeout(wait),
        None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
    };
    match note {
        Ok(Note::Changed) => {}
        Ok(Note::Ended) => return Next::Ended,
        Err(RecvTimeoutError::Timeout) => return Next::Ask,
        Ok(Note::Stop) | Err(RecvTimeoutError::Disconnected) => return Next::Stop,
    }

    std::thread::sleep(SETTLE);
    let mut ended = false;
    for note in heard.try_iter() {
        match note {
            Note::Changed => {}
            Note::Ended => ended = true,
            Note::Stop => return Next::Stop,
        }
    }
    match ended {
        true => Next::Ended,
        false => Next::Change,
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

/// What `program` prints for `args`, within [`QUERY_LIMIT`]; a slower one is ended.
fn run(program: &str, args: &[&str]) -> io::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;

    // Read aside: the answer may be more than the pipe holds, and the read has no limit.
    let said = child.stdout.take();
    let (send, answer) = crossbeam_channel::bounded(1);
    std::thread::Builder::new()
        .name("klang-sinks-ask".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let read = said.map(|mut said| said.read_to_end(&mut bytes));
            let _ = send.send(read.map(|read| read.map(|_| bytes)));
        })?;
    let Ok(Some(Ok(bytes))) = answer.recv_timeout(QUERY_LIMIT) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other(format!("{args:?}: no answer")));
    };

    let status = child.wait()?;
    if !status.success() {
        return Err(io::Error::other(format!("{args:?}: {status}")));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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
