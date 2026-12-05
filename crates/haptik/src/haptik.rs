//! The handle the player holds: a thread that owns the connection, and what it
//! shares with the player (status, devices, prefs, the music waiting to be heard).

use std::fmt;
use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use klang_dsp::Levels;

use crate::engine::{CALL, Connect, Engine, Status};
use crate::follow::Sample;
use crate::prefs::{DevicePrefs, Prefs};
use crate::protocol;
use crate::session::DeviceState;
use crate::ws::Endpoint;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
/// About 12 s of windows; more than that waiting means the thread is stuck.
const MAX_PENDING: usize = 512;

/// The address was not a `ws://` one Intiface Central uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadAddress(String);

impl fmt::Display for BadAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "that is not an address Intiface Central uses: {}, for example ws://127.0.0.1:12345",
            self.0
        )
    }
}

impl std::error::Error for BadAddress {}

/// What a device can be driven to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    Vibrate,
    Oscillate,
    Rotate,
    Constrict,
    Inflate,
    /// Moves along a line, as a stroker does.
    Linear,
}

impl Ability {
    /// `None` for an actuator type that is not driven.
    fn of(kind: &str) -> Option<Ability> {
        match kind {
            "Vibrate" => Some(Ability::Vibrate),
            "Oscillate" => Some(Ability::Oscillate),
            "Rotate" => Some(Ability::Rotate),
            "Constrict" => Some(Ability::Constrict),
            "Inflate" => Some(Ability::Inflate),
            _ => None,
        }
    }
}

/// A device Intiface Central lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    /// Intiface's index, which the calls on [`Haptik`] take.
    pub index: u32,
    /// Its key in [`Prefs`]: the name, or `name#index` when two share a name.
    pub name: String,
    pub abilities: Vec<Ability>,
    pub prefs: DevicePrefs,
    /// What was last sent to it, from 0 to 1.
    pub now: f32,
}

/// A device without the player's settings.
struct Listed {
    index: u32,
    key: String,
    abilities: Vec<Ability>,
    now: f32,
}

/// What the thread tells the player and what the player tells it.
struct State {
    prefs: Prefs,
    status: Status,
    devices: Vec<Listed>,
    /// Windows fed since the thread last looked.
    pending: Vec<Sample>,
    /// Paused or stopped: levels still in flight from the player are dropped.
    held: bool,
}

type Shared = Arc<Mutex<State>>;

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

enum Command {
    Halt,
}

struct TcpConnect;

impl Connect for TcpConnect {
    type Link = TcpStream;

    fn connect(&self, endpoint: &Endpoint) -> io::Result<TcpStream> {
        let addrs = (endpoint.host.as_str(), endpoint.port).to_socket_addrs()?;
        let mut last = io::Error::from(io::ErrorKind::NotFound);
        for addr in addrs {
            match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
                Ok(stream) => {
                    stream.set_nodelay(true)?;
                    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
                    return Ok(stream);
                }
                Err(error) => last = error,
            }
        }
        Err(last)
    }
}

/// Owns the thread. Dropping it stops the devices and joins the thread.
pub struct Haptik {
    shared: Shared,
    /// Taken on drop, which ends the thread.
    commands: Option<Sender<Command>>,
    thread: Option<JoinHandle<()>>,
}

impl Haptik {
    /// Connects in the background to `url` (`ws://host:port`), and again after
    /// every failure with a growing pause.
    pub fn start(url: &str, prefs: Prefs) -> Result<Haptik, BadAddress> {
        let endpoint = Endpoint::parse(url).map_err(BadAddress)?;
        let prefs = prefs.sanitized();
        let mut engine = Engine::new(TcpConnect, endpoint);
        engine.set_prefs(prefs.clone());

        let shared = Arc::new(Mutex::new(State {
            prefs,
            status: Status::Connecting,
            devices: Vec::new(),
            pending: Vec::new(),
            held: false,
        }));
        let (commands, inbox) = mpsc::channel();
        let thread = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || run(&shared, &inbox, engine))
        };
        Ok(Haptik {
            shared,
            commands: Some(commands),
            thread: Some(thread),
        })
    }

    /// Hands on analysis windows; never blocks, and drops them when the thread
    /// is behind.
    pub fn feed(&self, levels: &[Levels]) {
        let mut state = lock(&self.shared);
        if state.held {
            return;
        }
        let room = MAX_PENDING.saturating_sub(state.pending.len());
        let samples = levels.iter().take(room).map(|window| Sample {
            level: window.level,
            low: window.low,
            beat: window.beat,
        });
        state.pending.extend(samples);
    }

    /// The music paused or stopped: stops every device now.
    pub fn halt(&self) {
        let mut state = lock(&self.shared);
        state.pending.clear();
        state.held = true;
        drop(state);
        self.send(Command::Halt);
    }

    /// The music plays again: levels drive the devices again.
    pub fn go(&self) {
        lock(&self.shared).held = false;
    }

    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }

    /// The devices Intiface lists, with their settings; empty while not connected.
    pub fn devices(&self) -> Vec<Device> {
        let state = lock(&self.shared);
        let listed = |device: &Listed| Device {
            index: device.index,
            name: device.key.clone(),
            abilities: device.abilities.clone(),
            prefs: state.prefs.device(&device.key),
            now: device.now,
        };
        state.devices.iter().map(listed).collect()
    }

    /// What the player stores.
    pub fn prefs(&self) -> Prefs {
        lock(&self.shared).prefs.clone()
    }

    /// New device settings for the running connection, used from the next call.
    pub fn set_prefs(&self, prefs: Prefs) {
        lock(&self.shared).prefs = prefs.sanitized();
    }

    fn send(&self, command: Command) {
        let Some(commands) = &self.commands else {
            return;
        };
        // The thread is gone only when it panicked; nothing to tell then.
        let _ = commands.send(command);
    }
}

impl Drop for Haptik {
    fn drop(&mut self) {
        self.commands.take();
        let Some(thread) = self.thread.take() else {
            return;
        };
        let _ = thread.join();
    }
}

/// The thread: commands as they come, the music once per `CALL`.
fn run(shared: &Shared, inbox: &mpsc::Receiver<Command>, mut engine: Engine<TcpConnect>) {
    let mut next = Instant::now() + CALL;
    loop {
        let wait = next.saturating_duration_since(Instant::now());
        match inbox.recv_timeout(wait) {
            Ok(command) => {
                engine.set_prefs(lock(shared).prefs.clone());
                handle(&mut engine, command);
            }
            Err(RecvTimeoutError::Timeout) => {
                next = Instant::now() + CALL;
                let (prefs, samples) = {
                    let mut state = lock(shared);
                    (state.prefs.clone(), std::mem::take(&mut state.pending))
                };
                engine.set_prefs(prefs);
                engine.tick(&samples, |engine| publish(shared, engine));
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        publish(shared, &engine);
    }
}

fn handle(engine: &mut Engine<TcpConnect>, command: Command) {
    match command {
        Command::Halt => engine.stop(),
    }
}

fn publish(shared: &Shared, engine: &Engine<TcpConnect>) {
    let devices = engine.state().map(listing).unwrap_or_default();
    let status = engine.status();
    let mut state = lock(shared);
    state.devices = devices;
    state.status = status;
}

/// The abilities once each, in the order they first appear.
fn distinct(abilities: impl Iterator<Item = Ability>) -> Vec<Ability> {
    let mut seen = Vec::new();
    for ability in abilities {
        if !seen.contains(&ability) {
            seen.push(ability);
        }
    }
    seen
}

fn listing(state: &DeviceState) -> Vec<Listed> {
    let keys = state.keys();
    let listed = |device: &protocol::Device| {
        let actuators = device.actuators.iter().filter_map(|a| Ability::of(&a.kind));
        let axes = device.axes.iter().map(|_| Ability::Linear);
        Listed {
            index: device.index,
            key: keys[&device.index].clone(),
            abilities: distinct(actuators.chain(axes)),
            now: state.now(device),
        }
    };
    state.devices.values().map(listed).collect()
}

#[cfg(test)]
mod tests;
