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
use crate::output::{self, Output};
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
            let out = match output::open(
                config.device.as_deref(),
                config.layout,
                wires.events.clone(),
            ) {
                Ok(out) => out,
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            // The status is whole before the caller reads it: e.g. whether points can be
            // heard binaurally, known once the mixer is made.
            let render = Render::new(out, &config, wires);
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
    wires: Wires,
    mixer: Mixer,
    pace: Pace,
    heard: VecDeque<(Instant, Levels)>,
}

impl Render {
    fn new(out: Output, config: &Config, wires: Wires) -> Render {
        let opener = Opener {
            rate: out.rate,
            decoding: Decoding::Pool,
        };
        let mixer = Mixer::new(opener, out.layout, config, wires.events.clone());
        Render {
            pace: Pace::new(out.rate, AHEAD_S, Instant::now()),
            out,
            wires,
            mixer,
            heard: VecDeque::with_capacity(WINDOWS_AHEAD),
        }
    }

    fn run(mut self) {
        loop {
            while let Ok(command) = self.wires.commands.try_recv() {
                if self.mixer.handle(command) == Flow::Quit {
                    return;
                }
            }

            if self.wants_block() {
                self.render_block();
            } else {
                let flow = match self.wires.commands.recv_timeout(IDLE) {
                    Ok(command) => self.mixer.handle(command),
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
    }
}
