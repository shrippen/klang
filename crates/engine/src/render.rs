//! The render thread: drives the mixer in real time into the output device.
//!
//! ```text
//!  commands ─▶ Mixer ─▶ blocks ─▶ output ring ─▶ cpal callback
//!                └─ levels, each held until the speaker plays it
//! ```
//! Renders only while the ring has room and no more than `AHEAD_S` ahead of the speaker;
//! less while a head is followed (`lead.rs`).

mod lag;
mod lead;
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
use crate::output::{self, Lingering, Output, Wanted};
use crate::pace::Pace;
use crate::reserve::Reserved;
use crate::{Command, Config, Error, Event, Loss, Sharing, Status};
use lead::{AHEAD_S, Lead};

/// Measured windows that may wait to be heard: 3.4 s at 48 kHz, more than `AHEAD_S` and a
/// slow device's latency. Room for them from the start: each is 8 KB.
const WINDOWS_AHEAD: usize = 160;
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
/// and returns once it is open, or known not to open.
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
            let mut lingering = Lingering::default();
            let open =
                |wanted: &Wanted| output::open(wanted, None, &mut lingering, wires.events.clone());
            let (out, wanted) = first_or_closed(wanted, &wires.events, open);
            // The status is whole before the caller reads it: e.g. whether points can be
            // heard binaurally, known once the mixer is made.
            let mut render = Render::new(out, wanted, &config, wires);
            render.lingering = lingering;
            render.publish();
            let _ = ready_tx.send(());
            render.run();
        })
        .map_err(|e| Error::Device(e.to_string()))?;

    match ready.recv() {
        Ok(()) => Ok(thread),
        Err(_) => Err(Error::Device("the render thread ended".into())),
    }
}

/// What to open for `wanted`, best first; `before` is what played until now, none at the
/// start. The output before stands in if it is another device, or was shared and is another
/// wish: never a card alone that is asked for shared, nor the wish that just failed. Else a
/// card asked for alone is tried shared. The default device comes last.
///
/// ```text
///  wanted ─✗─▶ before, or the same card shared ─✗─▶ default device
/// ```
fn attempts(wanted: &Wanted, before: Option<&Wanted>) -> Vec<Wanted> {
    let shared = |device| Wanted {
        device,
        sharing: Sharing::Shared,
        rates: wanted.rates,
        rate: None,
        layout: wanted.layout,
    };
    let mut attempts = vec![wanted.clone()];
    match before.filter(|before| may_stand_in(before, wanted)) {
        Some(before) => attempts.push(before.clone()),
        None if wanted.sharing == Sharing::Exclusive => {
            attempts.push(shared(wanted.device.clone()));
        }
        None => {}
    }

    let default = shared(None);
    if !attempts.contains(&default) {
        attempts.push(default);
    }
    attempts
}

fn may_stand_in(before: &Wanted, wanted: &Wanted) -> bool {
    let same = match (&before.device, &wanted.device) {
        (Some(a), Some(b)) => a == b || output::same_card(a, b),
        (a, b) => a == b,
    };
    !same || (before.sharing == Sharing::Shared && before != wanted)
}

/// The first of `attempts` that opens, what it was opened as, and why the first one did not,
/// if it is not that. All failed: why the first one did.
fn open_first(
    attempts: Vec<Wanted>,
    mut open: impl FnMut(&Wanted) -> Result<Output, Error>,
) -> Result<(Output, Wanted, Option<Error>), Error> {
    let asked = attempts.first().and_then(|wanted| wanted.device.clone());
    let mut first = None;
    for wanted in attempts {
        match open(&wanted) {
            Ok(mut out) => {
                if let (Some(_), Some(opened)) = (&first, &mut out.opened) {
                    opened.held = output::held(asked.as_deref(), &opened.id);
                }
                return Ok((out, wanted, first));
            }
            Err(error) => {
                log::warn!("{error}");
                // No device at all explains every other refusal.
                if error == Error::NoDevice {
                    first = Some(error);
                    continue;
                }
                first.get_or_insert(error);
            }
        }
    }
    Err(first.unwrap_or(Error::NoDevice))
}

/// The first output, as [`attempts`] has it: music comes either way. What was said of the
/// first try is told.
fn first(
    wanted: Wanted,
    events: &Sender<Event>,
    open: impl FnMut(&Wanted) -> Result<Output, Error>,
) -> Result<(Output, Wanted), Error> {
    let (out, opened_as, error) = open_first(attempts(&wanted, None), open)?;
    if let Some(error) = error {
        let _ = events.send(Event::output_failed(&error));
    }
    Ok((out, opened_as))
}

/// As [`first`]; where nothing opens, a closed output: klang runs on without sound, and the
/// output is asked for again as after a loss (a computer whose card comes later).
fn first_or_closed(
    wanted: Wanted,
    events: &Sender<Event>,
    open: impl FnMut(&Wanted) -> Result<Output, Error>,
) -> (Output, Wanted) {
    match first(wanted.clone(), events, open) {
        Ok(opened) => opened,
        Err(error) => {
            let _ = events.send(Event::DeviceLost {
                why: error.to_string(),
                cause: Loss::Gone,
            });
            (Output::closed(wanted.layout), wanted)
        }
    }
}

struct Render {
    out: Output,
    /// What `out` was opened as.
    wanted: Wanted,
    wires: Wires,
    mixer: Mixer,
    pace: Pace,
    lead: Lead,
    heard: VecDeque<(Instant, Levels)>,
    /// Since when the ring of a paused output is empty.
    emptied: Option<Instant>,
    /// While the card plays out to change its rate.
    drain: Option<retune::Drain>,
    /// Outputs opened, `out` included: [`Status::openings`].
    openings: u64,
    /// Given up only once their cards are free; let go with the thread.
    lingering: Lingering,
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
            lead: Lead::new(Instant::now()),
            out,
            wanted,
            wires,
            mixer,
            heard: VecDeque::with_capacity(WINDOWS_AHEAD),
            emptied: None,
            drain: None,
            openings: 1,
            lingering: Lingering::default(),
        }
    }

    fn run(mut self) {
        let events = self.wires.events.clone();
        let mut open = |wanted: &Wanted, kept: Option<Reserved>, lingering: &mut Lingering| {
            output::open(wanted, kept, lingering, events.clone())
        };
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
        // The card is the other program's now: not to stand in, however it is shared.
        self.wanted.device = None;
        self.wanted.sharing = Sharing::Shared;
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

    /// Plays on through `wanted`, or what stands in for it ([`attempts`]). The old output
    /// closes first: some devices can be opened only once.
    fn switch(&mut self, wanted: Wanted) {
        let events = self.wires.events.clone();
        let mut lingering = std::mem::take(&mut self.lingering);
        self.switch_by(wanted, |wanted, kept| {
            output::open(wanted, kept, &mut lingering, events.clone())
        });
        self.lingering = lingering;
    }

    /// `open` gets the reservation of the old output with its first try.
    fn switch_by(
        &mut self,
        wanted: Wanted,
        mut open: impl FnMut(&Wanted, Option<Reserved>) -> Result<Output, Error>,
    ) {
        let mut kept = self.out.close();
        let attempts = attempts(&wanted, Some(&self.wanted));
        let event = match open_first(attempts, |wanted| open(wanted, kept.take())) {
            Ok((out, opened_as, error)) => {
                self.wanted = opened_as;
                self.play_on(out);
                error.map(|error| Event::output_failed(&error))
            }
            Err(error) => Some(Event::DeviceLost {
                why: error.to_string(),
                cause: Loss::Gone,
            }),
        };
        if let Some(event) = event {
            let _ = self.wires.events.send(event);
        }
    }

    /// Through `out` from now on. Lost is what the old output had not played yet (`AHEAD_S`
    /// at most) and the moment new filters take to find in.
    fn play_on(&mut self, out: Output) {
        self.mixer.move_to(out.rate, out.layout);
        self.pace = Pace::new(out.rate, AHEAD_S, Instant::now());
        self.lead = Lead::new(Instant::now());
        self.heard.clear();
        self.out = out;
        self.drain = None;
        self.mixer.forget_refused();
        self.mixer.follow(retune::follows(&self.out, &self.wanted));
        self.openings += 1;
    }

    /// Room in the ring, not too far ahead, and not paused to silence.
    fn wants_block(&mut self) -> bool {
        let channels = self.out.layout.channels();
        let ahead = self.ahead_frames() as f64 / f64::from(self.out.rate);
        if self.mixer.silent() {
            self.lead.rest();
            return false;
        }
        let period_us = self.out.period_us.load(Ordering::Relaxed);
        self.out.ring.slots() >= BLOCK * channels
            && ahead < self.lead.seconds(self.mixer.hurried(), period_us)
            && self.pace.allows(Instant::now())
    }

    fn ahead_frames(&self) -> usize {
        let capacity = self.out.ring.buffer().capacity();
        (capacity - self.out.ring.slots()) / self.out.layout.channels()
    }

    /// One block into the ring; its levels are due when the speaker plays it.
    fn render_block(&mut self) {
        self.lead.block(self.ahead_frames(), Instant::now());
        let ahead = self.ahead_frames() + self.mixer.latency();
        let device = self.latency();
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
    fn publish(&mut self) {
        let unheard = self.unheard_frames(Instant::now());
        let Ok(mut status) = self.wires.status.try_lock() else {
            return;
        };
        self.mixer.publish(&mut status, unheard);
        status.openings = self.openings;
        // Compared first: the render thread does not copy the id on every round.
        if status.output.as_ref() != self.out.opened() {
            status.output = self.out.opened().cloned();
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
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
        output::open(&wanted, None, &mut Lingering::default(), events.clone())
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

    /// Exclusive and without any device: that there is none is the reason, not the card.
    #[test]
    fn no_device_is_the_reason_before_any_other() {
        let none = |wanted: &Wanted| match wanted.sharing {
            Sharing::Exclusive => Err(Error::NotExclusive(Denied::NoCard)),
            Sharing::Shared => Err(Error::NoDevice),
        };
        let (events, _told) = crossbeam_channel::unbounded();
        assert_eq!(
            first(busy_card(), &events, none).err(),
            Some(Error::NoDevice)
        );
    }

    #[test]
    fn with_no_default_either_the_start_fails() {
        let (events, _told) = crossbeam_channel::unbounded();
        let none = |_: &Wanted| Err(Error::NoDevice);
        assert!(first(busy_card(), &events, none).is_err());
    }

    const CARD: &str = "alsa:front:CARD=Busy,DEV=0";
    pub(super) const OTHER: &str = "alsa:front:CARD=Other,DEV=0";

    pub(super) fn want(device: Option<&str>, sharing: Sharing) -> Wanted {
        Wanted {
            device: device.map(String::from),
            sharing,
            rates: Rates::Fixed,
            rate: None,
            layout: Layout::Stereo,
        }
    }

    /// A render thread's state after `playing` opened, on the silent device.
    pub(super) fn render_of(playing: Wanted) -> (Render, Receiver<Event>) {
        let (_commands, commands) = crossbeam_channel::unbounded();
        let (events, told) = crossbeam_channel::unbounded();
        let (levels, _heard) = crossbeam_channel::bounded(1);
        let out = silent(&events).expect("the silent device");
        let wires = Wires {
            commands,
            events,
            levels,
            status: Arc::default(),
        };
        (Render::new(out, playing, &Config::default(), wires), told)
    }

    type Asked = Vec<(Option<String>, Sharing)>;

    /// Switches to `wanted` where `opens` says which tries come about; what was tried.
    fn switched(render: &mut Render, wanted: Wanted, opens: impl Fn(&Wanted) -> bool) -> Asked {
        let events = render.wires.events.clone();
        let mut asked = Asked::new();
        render.switch_by(wanted, |wanted, _| {
            asked.push((wanted.device.clone(), wanted.sharing));
            match opens(wanted) {
                true => silent(&events),
                false => Err(Error::Device(format!("{:?} busy", wanted.sharing))),
            }
        });
        asked
    }

    fn of(wanted: &[(Option<&str>, Sharing)]) -> Asked {
        wanted
            .iter()
            .map(|(device, sharing)| (device.map(String::from), *sharing))
            .collect()
    }

    /// The default stands in and the first reason is told.
    fn assert_default_stands_in(render: &Render, told: &Receiver<Event>, first: Sharing) {
        assert_eq!(render.wanted.device, None);
        assert_eq!(render.out.opened().map(|o| o.held), Some(Held::Fallback));
        let why = Error::Device(format!("{first:?} busy"));
        assert_eq!(
            told.try_iter().collect::<Vec<_>>(),
            [Event::output_failed(&why)]
        );
    }

    /// Switched off and the card does not open shared: not alone again.
    #[test]
    fn switching_off_never_takes_the_card_alone_again() {
        let (mut render, told) = render_of(want(Some(CARD), Sharing::Exclusive));
        let asked = switched(&mut render, want(Some(CARD), Sharing::Shared), |w| {
            w.device.is_none()
        });
        assert_eq!(
            asked,
            of(&[(Some(CARD), Sharing::Shared), (None, Sharing::Shared)])
        );
        assert_default_stands_in(&render, &told, Sharing::Shared);
    }

    /// Lost and held by another program: the same wish is not tried twice.
    #[test]
    fn a_lost_card_that_does_not_open_leaves_the_default() {
        let (mut render, told) = render_of(want(Some(CARD), Sharing::Exclusive));
        let asked = switched(&mut render, want(Some(CARD), Sharing::Exclusive), |w| {
            w.device.is_none()
        });
        assert_eq!(
            asked,
            of(&[
                (Some(CARD), Sharing::Exclusive),
                (Some(CARD), Sharing::Shared),
                (None, Sharing::Shared)
            ])
        );
        assert_default_stands_in(&render, &told, Sharing::Exclusive);
    }

    #[test]
    fn a_device_that_does_not_open_leaves_the_one_before_playing() {
        let (mut render, told) = render_of(want(Some(OTHER), Sharing::Shared));
        let asked = switched(&mut render, want(Some(CARD), Sharing::Exclusive), |w| {
            w.device.as_deref() == Some(OTHER)
        });
        assert_eq!(
            asked,
            of(&[
                (Some(CARD), Sharing::Exclusive),
                (Some(OTHER), Sharing::Shared)
            ])
        );
        assert_eq!(render.wanted.device.as_deref(), Some(OTHER));
        assert_eq!(told.try_iter().count(), 1);
    }

    #[test]
    fn only_without_a_default_is_the_output_lost() {
        let (mut render, told) = render_of(want(Some(OTHER), Sharing::Shared));
        let asked = switched(&mut render, want(Some(CARD), Sharing::Shared), |_| false);
        assert_eq!(
            asked,
            of(&[
                (Some(CARD), Sharing::Shared),
                (Some(OTHER), Sharing::Shared),
                (None, Sharing::Shared)
            ])
        );
        let lost = Event::DeviceLost {
            why: Error::Device("Shared busy".into()).to_string(),
            cause: Loss::Gone,
        };
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [lost]);
    }

    /// Given back, and then the default does not open either.
    #[test]
    fn a_card_given_back_is_not_taken_again_without_a_default() {
        let bus = Bus::start();
        let (mut render, _told) = render_of(want(Some(CARD), Sharing::Exclusive));
        render.out.hold(bus.take().unwrap().expect("a bus"));
        let client = bus.client();
        let asking = std::thread::spawn(move || ask_release(&client, 11));
        let limit = Instant::now() + Duration::from_secs(5);
        while render.out.opened().is_some() {
            assert!(Instant::now() < limit, "never closed");
            render.give_back();
            std::thread::sleep(IDLE);
        }
        asking.join().unwrap();

        let asked = switched(&mut render, want(None, Sharing::Shared), |_| false);
        // Not shared either: the card is the other program's.
        assert_eq!(asked, of(&[(None, Sharing::Shared)]));
    }

    /// A card asked for by a higher priority is closed, then given up: the engine tells
    /// of it as of a lost device. Opens the silent device only.
    #[test]
    fn a_card_asked_back_is_closed_and_told_of() {
        let bus = Bus::start();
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
        let mut out = output::open(
            &wanted,
            None,
            &mut Lingering::default(),
            wires.events.clone(),
        )
        .expect("the silent device");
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
