//! The logic over any way of connecting: follows the music, keeps a session
//! open and reopens it after an error.

use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::follow::{Follow, Followers, Levels, Sample};
use crate::prefs::Prefs;
use crate::session::{Beat, DeviceState, Drive, Session, TestError};
use crate::ws::{Endpoint, Link};

/// One call of `audio` is about this long.
pub const CALL: Duration = Duration::from_millis(50);
/// Calls to wait after a failure, doubling up to the max.
const BACKOFF_MIN: u32 = 40;
const BACKOFF_MAX: u32 = 600;
/// How long a device's test drives it.
const TEST_HOLD: Duration = Duration::from_millis(500);

const UNREACHABLE: &str = "Intiface Central is not reachable. Start its server.";
const UNDRIVABLE: &str = "that device cannot be driven";
const NOT_DRIVEN: &str = "turn Active and the device on first";
const NOT_THERE: &str = "that device is not connected";

pub trait Connect {
    type Link: Link;

    fn connect(&self, endpoint: &Endpoint) -> io::Result<Self::Link>;
}

/// How far the connection to Intiface Central is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Disconnected { why: String, retry_in: Duration },
    Connecting,
    Connected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    Start,
    Stop,
}

pub struct Engine<C: Connect> {
    connector: C,
    endpoint: Endpoint,
    followers: Followers,
    prefs: Prefs,
    session: Option<Session<C::Link>>,
    /// Calls left before the next attempt to connect.
    wait: u32,
    penalty: u32,
    /// What the last failure was.
    why: String,
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0x9E37_79B9, |since| since.as_nanos() as u64)
}

impl<C: Connect> Engine<C> {
    pub fn new(connector: C, endpoint: Endpoint) -> Self {
        Engine {
            connector,
            endpoint,
            followers: Followers::default(),
            prefs: Prefs::default(),
            session: None,
            wait: 0,
            penalty: 0,
            why: String::new(),
        }
    }

    pub fn set_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
    }

    pub fn status(&self) -> Status {
        match (&self.session, self.penalty) {
            (Some(_), _) => Status::Connected,
            (None, 0) => Status::Connecting,
            (None, _) => Status::Disconnected {
                why: self.why.clone(),
                retry_in: CALL.saturating_mul(self.wait),
            },
        }
    }

    /// The devices Intiface lists; `None` while not connected.
    pub fn state(&self) -> Option<&DeviceState> {
        self.session.as_ref().map(|session| &session.state)
    }

    fn open(&self) -> Result<Session<C::Link>, String> {
        let link = self
            .connector
            .connect(&self.endpoint)
            .map_err(|e| e.to_string())?;
        Session::open(link, &self.endpoint, seed())
    }

    fn fail(&mut self, why: &str) {
        log::warn!("Intiface Central: {why}");
        self.why = why.to_string();
        self.session = None;
        self.penalty = (self.penalty * 2).clamp(BACKOFF_MIN, BACKOFF_MAX);
        self.wait = self.penalty;
    }

    /// Makes sure a session is open, if the backoff allows; each call counts
    /// as one call towards the end of the backoff.
    fn ensure(&mut self) -> bool {
        if self.session.is_some() {
            return true;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        self.connect_now()
    }

    /// Opens a session now, whatever the backoff says.
    fn connect_now(&mut self) -> bool {
        if self.session.is_some() {
            return true;
        }
        match self.open() {
            Ok(session) => {
                self.session = Some(session);
                self.penalty = 0;
                true
            }
            Err(why) => {
                self.fail(&why);
                false
            }
        }
    }

    #[cfg(test)]
    /// Drives the devices to follow `samples`; also reads the server and
    /// keeps it pinged, so call it every `CALL`, with no samples when silent.
    pub fn audio(&mut self, samples: &[Sample]) {
        self.tick(samples, |_| {});
    }

    /// Like `audio`; `ready` sees the engine after the server was read and
    /// before any command goes out, so what it publishes is never behind.
    pub fn tick(&mut self, samples: &[Sample], ready: impl FnOnce(&Self)) {
        let levels = self.followers.feed(samples);
        if !self.ensure() {
            ready(self);
            return;
        }

        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let Err(why) = session.listen() {
            self.fail(&why);
            ready(self);
            return;
        }
        ready(self);

        let prefs = &self.prefs;
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let Err(why) = session.send_drive(|key| drive_for(prefs, &levels, key)) {
            self.fail(&why);
        }
    }

    pub fn scan(&mut self, scan: Scan) -> Result<(), String> {
        if !self.connect_now() {
            return Err(UNREACHABLE.to_string());
        }
        let Some(session) = self.session.as_mut() else {
            return Err(UNREACHABLE.to_string());
        };
        let sent = match scan {
            Scan::Start => session.scan(),
            Scan::Stop => session.stop_scan(),
        };
        sent.inspect_err(|why| self.fail(why))
    }

    /// Stops one device, if it is connected.
    pub fn stop_device(&mut self, key: &str) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let Some(index) = session.state.index_of(key) else {
            return;
        };
        if let Err(why) = session.stop_device(index) {
            self.fail(&why);
        }
    }

    /// Drives one device at the master times its own device cap for a moment.
    pub fn test(&mut self, key: &str) -> Result<(), String> {
        let Some(value) = strength_of(&self.prefs, key) else {
            return Err(NOT_DRIVEN.to_string());
        };
        if !self.connect_now() {
            return Err(UNREACHABLE.to_string());
        }

        let Some(session) = self.session.as_mut() else {
            return Err(UNREACHABLE.to_string());
        };
        let Some(index) = session.state.index_of(key) else {
            return Err(NOT_THERE.to_string());
        };
        let tested = session.test(index, value, TEST_HOLD);
        match tested {
            Ok(()) => Ok(()),
            Err(TestError::Undrivable) => Err(UNDRIVABLE.to_string()),
            Err(TestError::Send(why)) => {
                self.fail(&why);
                Err(why)
            }
        }
    }

    /// Stops every device, for a pause or the end of the music.
    pub fn stop(&mut self) {
        self.followers.reset();
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let Err(why) = session.stop_all() {
            self.fail(&why);
        }
    }
}

/// The master times a device's own cap; `None` when it must not be driven.
fn strength_of(prefs: &Prefs, key: &str) -> Option<f32> {
    let device = prefs.device(key);
    if !prefs.active || !device.on {
        return None;
    }
    Some(prefs.master * device.device_cap)
}

/// How a device is driven now; `None` when it must not be.
fn drive_for(prefs: &Prefs, levels: &Levels, key: &str) -> Option<Drive> {
    let strength = strength_of(prefs, key)?;
    let follow = prefs.follows(key);
    let beat = match (follow, levels.hit()) {
        (Follow::Beat, true) => Beat::Hit,
        (Follow::Beat, false) => Beat::Wait,
        _ => Beat::Off,
    };
    Some(Drive {
        value: levels.get(follow) * strength,
        strength,
        beat,
    })
}

impl<C: Connect> Drop for Engine<C> {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests;
