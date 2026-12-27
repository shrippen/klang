//! The render thread: drives the mixer in real time into the output device.
//!
//! ```text
//!  commands ─▶ Mixer ─▶ blocks ─▶ output ring ─▶ cpal callback
//!                └─ levels, each held until the speaker plays it
//! ```
//! Renders only while the ring has room and no more than `AHEAD_S` ahead of the speaker.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use klang_dsp::Levels;

use crate::deck::{Decoding, Opener};
use crate::mix::{BLOCK, Flow, Mixer};
use crate::output::{self, Output, Wanted};
use crate::pace::Pace;
use crate::{Command, Config, Error, Event, Status};

/// Rendered audio kept ahead of the speaker. More is safer, less reacts faster.
const AHEAD_S: f64 = 0.12;
/// Measured windows that may wait to be heard: 0.7 s at 48 kHz, more than `AHEAD_S` and a slow
/// device's latency. Room for them from the start: each is 8 KB.
const WINDOWS_AHEAD: usize = 32;
/// How long the thread sleeps when there is nothing to render.
const IDLE: Duration = Duration::from_millis(4);

pub(crate) struct Wires {
    pub(crate) commands: Receiver<Command>,
    pub(crate) events: Sender<Event>,
    pub(crate) levels: Sender<Levels>,
    pub(crate) status: Arc<Mutex<Status>>,
}

/// Opens the output on the render thread (a cpal stream stays on the thread that made it)
/// and returns once it is open or has failed.
pub(crate) fn spawn(config: Config, wires: Wires) -> Result<JoinHandle<()>, Error> {
    let (ready_tx, ready) = crossbeam_channel::bounded(1);

    // The decode pool's threads start here, not on the render thread with the first deck.
    crate::decoders::warm();
    let thread = std::thread::Builder::new()
        .name("klang-render".into())
        .spawn(move || {
            let wanted = Wanted {
                device: config.device.clone(),
                layout: config.layout,
            };
            let out = match output::open(&wanted, wires.events.clone()) {
                Ok(out) => out,
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            // The status is whole before the caller reads it: e.g. whether points can be
            // heard binaurally, known once the mixer is made.
            let render = Render::new(out, wanted, &config, wires);
            render.publish();
            let _ = ready_tx.send(Ok(()));
            render.run();
        })
        .map_err(|e| Error::Device(e.to_string()))?;

    match ready.recv() {
        Ok(Ok(())) => Ok(thread),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(Error::Device("the render thread ended".into())),
    }
}

struct Render {
    out: Output,
    /// What `out` was opened as.
    wanted: Wanted,
    wires: Wires,
    mixer: Mixer,
    pace: Pace,
    heard: VecDeque<(Instant, Levels)>,
}

impl Render {
    fn new(out: Output, wanted: Wanted, config: &Config, wires: Wires) -> Render {
        let opener = Opener {
            rate: out.rate,
            decoding: Decoding::Pool,
        };
        let mixer = Mixer::new(opener, out.layout, config, wires.events.clone());
        Render {
            pace: Pace::new(out.rate, AHEAD_S, Instant::now()),
            out,
            wanted,
            wires,
            mixer,
            heard: VecDeque::with_capacity(WINDOWS_AHEAD),
        }
    }

    fn run(mut self) {
        loop {
            while let Ok(command) = self.wires.commands.try_recv() {
                if self.obey(command) == Flow::Quit {
                    return;
                }
            }

            if self.wants_block() {
                self.render_block();
            } else {
                let flow = match self.wires.commands.recv_timeout(IDLE) {
                    Ok(command) => self.obey(command),
                    Err(RecvTimeoutError::Disconnected) => Flow::Quit,
                    Err(RecvTimeoutError::Timeout) => Flow::Go,
                };
                if flow == Flow::Quit {
                    return;
                }
            }

            self.release_levels();
            self.publish();
        }
    }

    fn obey(&mut self, command: Command) -> Flow {
        let Command::Output(wanted) = command else {
            return self.mixer.handle(command);
        };
        self.switch(wanted);
        Flow::Go
    }

    /// Plays on through `wanted`, or through the output before if that cannot be opened.
    /// The old one closes first: some devices can be opened only once.
    fn switch(&mut self, wanted: Wanted) {
        self.out.close();
        let error = match output::open(&wanted, self.wires.events.clone()) {
            Ok(out) => {
                self.wanted = wanted;
                self.play_on(out);
                return;
            }
            Err(error) => error,
        };

        let event = match output::open(&self.wanted, self.wires.events.clone()) {
            Ok(mut out) => {
                // The one before stands in for the one that did not open.
                if let Some(opened) = &mut out.opened {
                    opened.held = output::held(wanted.device.as_deref(), &opened.id);
                }
                self.play_on(out);
                Event::OutputFailed {
                    why: error.to_string(),
                }
            }
            Err(error) => Event::DeviceLost {
                why: error.to_string(),
            },
        };
        let _ = self.wires.events.send(event);
    }

    /// Through `out` from now on. Lost is what the old output had not played yet (`AHEAD_S`
    /// at most) and the moment new filters take to find in.
    fn play_on(&mut self, out: Output) {
        self.mixer.move_to(out.rate, out.layout);
        self.pace = Pace::new(out.rate, AHEAD_S, Instant::now());
        self.heard.clear();
        self.out = out;
    }

    /// Room in the ring, not too far ahead, and not paused to silence.
    fn wants_block(&mut self) -> bool {
        let channels = self.out.layout.channels();
        let ahead = self.ahead_frames() as f64 / f64::from(self.out.rate);
        !self.mixer.silent()
            && self.out.ring.slots() >= BLOCK * channels
            && ahead < AHEAD_S
            && self.pace.allows(Instant::now())
    }

    fn ahead_frames(&self) -> usize {
        let capacity = self.out.ring.buffer().capacity();
        (capacity - self.out.ring.slots()) / self.out.layout.channels()
    }

    /// One block into the ring; its levels are due when the speaker plays it.
    fn render_block(&mut self) {
        let ahead = self.ahead_frames() + self.mixer.latency();
        let device = Duration::from_micros(self.out.latency_us.load(Ordering::Relaxed));
        let due = Instant::now()
            + Duration::from_secs_f64(ahead as f64 / f64::from(self.out.rate))
            + device;

        let heard = &mut self.heard;
        let block = self.mixer.render(|levels| heard.push_back((due, levels)));
        for sample in block {
            // wants_block checked the room.
            let _ = self.out.ring.push(*sample);
        }
        self.pace.rendered(BLOCK);
    }

    fn release_levels(&mut self) {
        let now = Instant::now();
        while self.heard.front().is_some_and(|(due, _)| *due <= now) {
            if let Some((_, levels)) = self.heard.pop_front() {
                // A full channel means nobody reads fast enough; old levels are worthless.
                let _ = self.wires.levels.try_send(levels);
            }
        }
    }

    /// Shows the player where playback stands. Never waits: a reader holding the status
    /// skips one update.
    fn publish(&self) {
        let Ok(mut status) = self.wires.status.try_lock() else {
            return;
        };
        self.mixer.publish(&mut status);
        // Compared first: the render thread does not copy the id on every round.
        if status.output.as_ref() != self.out.opened() {
            status.output = self.out.opened().cloned();
        }
    }
}
