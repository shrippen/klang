//! The render thread: drives the mixer in real time into the output device.
//!
//! ```text
//!  commands ─▶ Mixer ─▶ blocks ─▶ output ring ─▶ cpal callback
//!                └─ levels, each held until the speaker plays it
//! ```
//! Renders only while the ring has room and no more than `AHEAD_S` ahead of the speaker.

mod retune;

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
use crate::reserve::Reserved;
use crate::{Command, Config, Error, Event, Loss, Sharing, Status};

/// Rendered audio kept ahead of the speaker. More is safer, less reacts faster.
const AHEAD_S: f64 = 0.12;
/// Measured windows that may wait to be heard: 0.7 s at 48 kHz, more than `AHEAD_S` and a slow
/// device's latency. Room for them from the start: each is 8 KB.
const WINDOWS_AHEAD: usize = 32;
/// How long the thread sleeps when there is nothing to render.
const IDLE: Duration = Duration::from_millis(4);
/// What [`Event::DeviceLost`] says of a card another program asked for.
const ASKED_BACK: &str = "another program asked for the device";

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
                sharing: config.sharing,
                rates: config.rates,
                rate: None,
                layout: config.layout,
            };
            let open = |wanted: &Wanted| output::open(wanted, None, wires.events.clone());
            let (out, wanted) = match first(wanted, &wires.events, open) {
                Ok(open) => open,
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

/// The first output. Music comes either way: a card that cannot be had alone is shared, one
/// that does not open at all (another program holds it) leaves the default to play on. What
/// was said of the first try is told.
///
/// ```text
///  asked ─✗─▶ same device, shared ─✗─▶ default device ─✗─▶ the first error
///             (only if asked alone)
/// ```
fn first(
    wanted: Wanted,
    events: &Sender<Event>,
    mut open: impl FnMut(&Wanted) -> Result<Output, Error>,
) -> Result<(Output, Wanted), Error> {
    let error = match open(&wanted) {
        Ok(out) => return Ok((out, wanted)),
        Err(error) => error,
    };
    log::warn!("{error}");
    let shared = Wanted {
        sharing: Sharing::Shared,
        ..wanted.clone()
    };
    if wanted.sharing == Sharing::Exclusive
        && let Ok(out) = open(&shared)
    {
        let _ = events.send(Event::output_failed(&error));
        return Ok((out, shared));
    }
    if wanted.device.is_none() {
        return Err(error);
    }

    let default = Wanted {
        device: None,
        ..shared
    };
    let Ok(mut out) = open(&default) else {
        return Err(error);
    };
    if let Some(opened) = &mut out.opened {
        opened.held = output::held(wanted.device.as_deref(), &opened.id);
    }
    let _ = events.send(Event::output_failed(&error));
    Ok((out, default))
}

struct Render {
    out: Output,
    /// What `out` was opened as.
    wanted: Wanted,
    wires: Wires,
    mixer: Mixer,
    pace: Pace,
    heard: VecDeque<(Instant, Levels)>,
    /// While the card plays out to change its rate.
    drain: Option<retune::Drain>,
}

impl Render {
    fn new(out: Output, wanted: Wanted, config: &Config, wires: Wires) -> Render {
        let opener = Opener {
            rate: out.rate,
            decoding: Decoding::Pool,
        };
        let mut mixer = Mixer::new(opener, out.layout, config, wires.events.clone());
        mixer.follow(retune::follows(&out, &wanted));
        Render {
            pace: Pace::new(out.rate, AHEAD_S, Instant::now()),
            out,
            wanted,
            wires,
            mixer,
            heard: VecDeque::with_capacity(WINDOWS_AHEAD),
            drain: None,
        }
    }

    fn run(mut self) {
        let events = self.wires.events.clone();
        let mut open =
            |wanted: &Wanted, kept: Option<Reserved>| output::open(wanted, kept, events.clone());
        loop {
            while let Ok(command) = self.wires.commands.try_recv() {
                if self.obey(command) == Flow::Quit {
                    return;
                }
            }

            self.give_back();
            let card = self.tune(Instant::now(), &mut open);
            if card == retune::Card::Takes && self.wants_block() {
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

    /// Closes a card another program asked for: heard like a lost device.
    fn give_back(&mut self) {
        if !self.out.asked_back() {
            return;
        }
        drop(self.out.close());
        let _ = self.wires.events.send(Event::DeviceLost {
            why: ASKED_BACK.into(),
            cause: Loss::TakenBack,
        });
    }

    fn obey(&mut self, command: Command) -> Flow {
        let Command::Output(wanted) = command else {
            return self.mixer.handle(command);
        };
        let wanted = self.keeping_rate(wanted);
        self.switch(wanted);
        Flow::Go
    }

    /// Plays on through `wanted`, or through the output before if that cannot be opened.
    /// The old one closes first: some devices can be opened only once.
    fn switch(&mut self, wanted: Wanted) {
        let kept = self.out.close();
        let error = match output::open(&wanted, kept, self.wires.events.clone()) {
            Ok(out) => {
                self.wanted = wanted;
                self.play_on(out);
                return;
            }
            Err(error) => error,
        };

        let event = match output::open(&self.wanted, None, self.wires.events.clone()) {
            Ok(mut out) => {
                // The one before stands in for the one that did not open.
                if let Some(opened) = &mut out.opened {
                    opened.held = output::held(wanted.device.as_deref(), &opened.id);
                }
                self.play_on(out);
                Event::output_failed(&error)
            }
            Err(error) => Event::DeviceLost {
                why: error.to_string(),
                cause: Loss::Gone,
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
        self.mixer.follow(retune::follows(&self.out, &self.wanted));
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

#[cfg(test)]
mod tests {
    use klang_dsp::Layout;

    use super::*;
    use crate::Denied;
    use crate::Rates;
    use crate::output::Held;
    use crate::reserve::tests::{Bus, ask_release};

    /// Stands in for the default device, which a test never opens.
    fn silent(events: &Sender<Event>) -> Result<Output, Error> {
        let wanted = Wanted {
            device: Some("alsa:null".into()),
            sharing: Sharing::Shared,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        };
        output::open(&wanted, None, events.clone())
    }

    fn busy_card() -> Wanted {
        Wanted {
            device: Some("alsa:front:CARD=Busy,DEV=0".into()),
            sharing: Sharing::Exclusive,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        }
    }

    /// Held by another program at the start, neither alone nor shared.
    #[test]
    fn a_card_busy_at_the_start_leaves_the_default_to_play_on() {
        let (events, told) = crossbeam_channel::unbounded();
        let mut asked = Vec::new();
        let opener = |wanted: &Wanted| {
            asked.push((wanted.device.clone(), wanted.sharing));
            match (&wanted.device, wanted.sharing) {
                (None, _) => silent(&events),
                (_, Sharing::Exclusive) => Err(Error::NotExclusive(Denied::Busy)),
                _ => Err(Error::Device("busy".into())),
            }
        };
        let (out, wanted) = first(busy_card(), &events, opener).expect("the default");

        let card = busy_card().device;
        assert_eq!(
            asked,
            [
                (card.clone(), Sharing::Exclusive),
                (card, Sharing::Shared),
                (None, Sharing::Shared)
            ]
        );
        assert_eq!((wanted.device, wanted.sharing), (None, Sharing::Shared));
        assert_eq!(out.opened().map(|open| open.held), Some(Held::Fallback));
        let why = Error::NotExclusive(Denied::Busy);
        assert_eq!(
            told.try_iter().collect::<Vec<_>>(),
            [Event::output_failed(&why)]
        );
    }

    #[test]
    fn with_no_default_either_the_start_fails() {
        let (events, _told) = crossbeam_channel::unbounded();
        let none = |_: &Wanted| Err(Error::NoDevice);
        assert!(first(busy_card(), &events, none).is_err());
    }

    /// A card asked for by a higher priority is closed, then given up: the engine tells
    /// of it as of a lost device. Opens the silent device only.
    #[test]
    fn a_card_asked_back_is_closed_and_told_of() {
        let bus = Bus::start("asked-back");
        let (_commands, commands) = crossbeam_channel::unbounded();
        let (events, told) = crossbeam_channel::unbounded();
        let (levels, _heard) = crossbeam_channel::bounded(1);
        let wires = Wires {
            commands,
            events,
            levels,
            status: Arc::default(),
        };
        let wanted = Wanted {
            device: Some("alsa:null".into()),
            sharing: Sharing::Shared,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        };
        let mut out = output::open(&wanted, None, wires.events.clone()).expect("the silent device");
        out.hold(bus.take().unwrap().expect("a bus"));
        let mut render = Render::new(out, wanted, &Config::default(), wires);

        let client = bus.client();
        let asking = std::thread::spawn(move || ask_release(&client, 11));
        let limit = Instant::now() + Duration::from_secs(5);
        while render.out.opened().is_some() {
            assert!(Instant::now() < limit, "never closed");
            render.give_back();
            std::thread::sleep(IDLE);
        }

        assert!(asking.join().unwrap(), "not given up");
        render.give_back();
        let lost = Event::DeviceLost {
            why: ASKED_BACK.into(),
            cause: Loss::TakenBack,
        };
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [lost]);
    }
}
