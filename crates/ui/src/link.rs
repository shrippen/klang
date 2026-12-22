//! The window's end of the wire: commands one way, questions that wait for their reply, and
//! the updates for the next poll. It keeps no player state, only the covers it was told of.

use std::collections::HashMap;
use std::io;
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use klang_wire as wire;
use klang_wire::{
    Command, Lines, Load, Outbox, Outcome, Query, Reply, ToService, ToWindow, Update,
};

/// The longest the window waits for a reply, or for room to send.
const ASK_WAIT: Duration = Duration::from_secs(30);
/// Said when the stream to the service is gone.
const GONE: &str = "klang's player stopped; start klang again";
/// Said when a reply did not come in time.
const SILENT: &str = "klang's player does not answer";

/// What serves the other end: waited for once the stream is ended.
pub(crate) trait Served {
    fn wait(self: Box<Self>);
}

impl Served for JoinHandle<()> {
    fn wait(self: Box<Self>) {
        let _ = self.join();
    }
}

/// A cover the service was asked for.
enum Picture {
    /// Not there yet, or failed: not asked again before the next `start` or `reconnect`.
    Asked,
    Loaded(String),
}

pub(crate) struct Link {
    /// None once the stream is gone.
    to: Option<UnixStream>,
    /// What the person reads once the stream is gone.
    gone: String,
    from: Receiver<ToWindow>,
    /// Updates for the next poll.
    held: Outbox,
    last_ask: u32,
    /// The id of the last load that got no reply; they count down from the top, the
    /// service's count up from 1.
    last_lost: i32,
    covers: HashMap<(String, i32), Picture>,
    /// Waited for when the link goes.
    service: Option<Box<dyn Served>>,
}

impl Link {
    /// A link over `stream`; `service` serves its other end.
    #[cfg(test)]
    pub(crate) fn over(stream: UnixStream, service: impl Served + 'static) -> io::Result<Link> {
        let lines = Lines::new(stream.try_clone()?);
        Link::welcomed(stream, lines, service)
    }

    /// As `over`, with `lines` that have read from `stream` already.
    pub(crate) fn welcomed(
        stream: UnixStream,
        lines: Lines<UnixStream>,
        service: impl Served + 'static,
    ) -> io::Result<Link> {
        stream.set_write_timeout(Some(ASK_WAIT))?;
        let from = read(lines)?;
        Ok(Link {
            to: Some(stream),
            gone: GONE.to_string(),
            from,
            held: Outbox::default(),
            last_ask: 0,
            last_lost: i32::MAX,
            covers: HashMap::new(),
            service: Some(Box::new(service)),
        })
    }

    /// A link to nothing: every ask is neutral, and the next poll says why.
    pub(crate) fn dead(why: &str) -> Link {
        let mut link = Link {
            to: None,
            gone: format!("{GONE}: {why}"),
            from: channel().1,
            held: Outbox::default(),
            last_ask: 0,
            last_lost: i32::MAX,
            covers: HashMap::new(),
            service: None,
        };
        link.say_gone();
        link
    }

    pub(crate) fn send(&mut self, command: Command) {
        if matches!(command, Command::Start | Command::Reconnect) {
            self.forget_failed();
            // The person asks anew: the reason may have been put away.
            if self.to.is_none() {
                self.say_gone();
            }
        }
        self.write(&ToService::Do(command));
    }

    /// The answer to `Update::Raise`: this window is open and has come to the front.
    pub(crate) fn raised(&mut self) {
        self.write(&ToService::Raised);
    }

    /// Waits for the reply; None if none can come.
    pub(crate) fn ask(&mut self, query: Query) -> Option<Reply> {
        self.ask_within(query, ASK_WAIT)
    }

    /// As `ask`, waiting at most `wait`.
    pub(crate) fn ask_within(&mut self, query: Query, wait: Duration) -> Option<Reply> {
        self.last_ask = self.last_ask.wrapping_add(1);
        let want = self.last_ask;
        self.write(&ToService::Ask { id: want, query });
        let until = Instant::now() + wait;
        while self.to.is_some() {
            let left = until.saturating_duration_since(Instant::now());
            match self.from.recv_timeout(left) {
                Ok(ToWindow::Reply { id, reply }) if id == want => return Some(reply),
                Ok(message) => self.receive(message),
                Err(RecvTimeoutError::Disconnected) => self.cut(),
                Err(RecvTimeoutError::Timeout) => {
                    self.trouble(SILENT);
                    return None;
                }
            }
        }
        None
    }

    /// Asks for a load; the id its report carries. Without a reply it ends as failed with
    /// the next poll, so no page waits for it or stays empty without a word.
    pub(crate) fn load(&mut self, load: Load) -> i32 {
        let kind = load.kind();
        if let Some(Reply::Id(id)) = self.ask(Query::Load(load)) {
            return id;
        }
        self.last_lost -= 1;
        // `ask` has said the silence itself; the end it says only once.
        let why = match self.to {
            Some(_) => SILENT.to_string(),
            None => {
                self.say_gone();
                self.gone.clone()
            }
        };
        self.held.push(ToWindow::Update(Update::Loaded {
            id: self.last_lost,
            kind,
            outcome: Outcome::Failed(why),
        }));
        self.last_lost
    }

    /// Changes a setting; the settings after it, for a slider reads them back at each step.
    /// None for a secret: the key store may ask the person first. This call does not wait
    /// for that; the next question does, for the service works in order. The settings come
    /// with a later poll.
    pub(crate) fn set_setting(&mut self, key: String, value: String) -> Option<Reply> {
        let secret = wire::SECRETS.contains(&key.as_str());
        self.send(Command::SetSetting { key, value });
        if secret {
            return None;
        }
        self.ask(Query::Settings)
    }

    /// The updates that arrived since the last poll, in order.
    pub(crate) fn poll(&mut self) -> Vec<Update> {
        while self.to.is_some() {
            match self.from.try_recv() {
                Ok(message) => self.receive(message),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.cut(),
            }
        }
        std::iter::from_fn(|| self.held.pop())
            .filter_map(|message| match message {
                ToWindow::Update(update) => Some(update),
                _ => None,
            })
            .collect()
    }

    /// The URL of the picture if the service told it, else "" and it is asked once.
    pub(crate) fn cover(&mut self, id: &str, size: i32) -> String {
        if id.is_empty() || size <= 0 {
            return String::new();
        }
        let key = (id.to_string(), size);
        match self.covers.get(&key) {
            // Trimmed from the cache since: ask again.
            Some(Picture::Loaded(url)) if !trimmed(url) => return url.clone(),
            Some(Picture::Asked) => return String::new(),
            _ => {}
        }
        self.covers.insert(key, Picture::Asked);
        self.send(Command::Cover {
            id: id.to_string(),
            size,
        });
        String::new()
    }

    fn write(&mut self, message: &ToService) {
        let Some(to) = &mut self.to else {
            return;
        };
        if let Err(why) = wire::send(to, message) {
            log::warn!("the service's stream: {why}");
            self.cut();
        }
    }

    /// Notes what concerns the covers and holds the update for the next poll.
    fn receive(&mut self, message: ToWindow) {
        match &message {
            ToWindow::Update(Update::Cover { id, size, url }) => {
                let picture = match url.is_empty() {
                    true => Picture::Asked,
                    false => Picture::Loaded(url.clone()),
                };
                self.covers.insert((id.clone(), *size as i32), picture);
            }
            // The service started anew: what failed may be asked for again.
            ToWindow::Update(Update::Ready { .. }) => self.forget_failed(),
            // A reply nobody waits for any more; the greeting is read before the link is.
            ToWindow::Reply { .. } | ToWindow::Welcome | ToWindow::Taken => return,
            _ => {}
        }
        self.held.push(message);
    }

    fn forget_failed(&mut self) {
        self.covers
            .retain(|_, picture| matches!(picture, Picture::Loaded(_)));
    }

    /// The stream is gone: said once.
    fn cut(&mut self) {
        let Some(to) = self.to.take() else {
            return;
        };
        // Fails only if it is shut already.
        let _ = to.shutdown(Shutdown::Both);
        self.say_gone();
    }

    fn say_gone(&mut self) {
        self.trouble(&self.gone.clone());
    }

    fn trouble(&mut self, why: &str) {
        let update = Update::Trouble(why.to_string());
        self.held.push(ToWindow::Update(update));
    }
}

/// Ends the stream and waits for the service: it writes the queue and the settings and closes
/// the output before the process ends.
impl Drop for Link {
    fn drop(&mut self) {
        if let Some(to) = self.to.take() {
            let _ = to.shutdown(Shutdown::Both);
        }
        if let Some(service) = self.service.take() {
            service.wait();
        }
    }
}

/// The messages as they arrive; disconnected at the end of the stream or a broken line.
fn read(mut lines: Lines<UnixStream>) -> io::Result<Receiver<ToWindow>> {
    let (messages, arrived) = channel();
    std::thread::Builder::new()
        .name("link-read".into())
        .spawn(move || {
            loop {
                let message = match lines.read() {
                    Ok(Some(message)) => message,
                    Ok(None) => return,
                    Err(why) => return log::warn!("the service's stream: {why}"),
                };
                if messages.send(message).is_err() {
                    return;
                }
            }
        })?;
    Ok(arrived)
}

/// The file of a `file://` URL is gone.
fn trimmed(url: &str) -> bool {
    url.strip_prefix("file://")
        .is_some_and(|path| !unescaped(path).exists())
}

/// The path with every `%XX` as its byte.
fn unescaped(path: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;

    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let hex: String = rest.by_ref().take(2).map(char::from).collect();
        bytes.push(u8::from_str_radix(&hex, 16).unwrap_or(byte));
    }
    PathBuf::from(std::ffi::OsString::from_vec(bytes))
}

#[cfg(test)]
mod tests;
