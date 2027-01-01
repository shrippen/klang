//! Follows how the listener's head is turned, so the music can stay where it is in the room.
//!
//! ```text
//!  Source: webcam ─▶ Sensor::look() ─▶ Turn ─▶ Follow ─▶ Head ─▶ whoever plays the music
//!          (later: headphones with sensors, a headset, …)  │
//!                                                          └─▶ State, for the window
//! ```
//! A new source is one more [`Source`] and a [`Sensor`] that says how the head stands in the
//! source's own frame. What is the front, noise, delay and a head out of sight are the same
//! for all of them (`follow.rs`).
//!
//! Pictures of the camera stay in memory for the moment they are looked at.

mod follow;
mod record;
mod turn;
mod webcam;

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use klang_dsp::Head;
use serde::{Deserialize, Serialize};

use follow::Follow;
pub use record::{Format, Glance};
pub use turn::Turn;
use webcam::Webcam;

/// How long a source that failed is left alone.
const RETRY: Duration = Duration::from_secs(3);
/// How often the head moves on meanwhile, back to the front.
const STEP: Duration = Duration::from_millis(33);
/// What is told of a source that panicked.
const CRASHED: &str = "it crashed";

/// What tells how the head is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    #[default]
    Webcam,
}

/// A source at work.
pub(crate) trait Sensor {
    /// Waits for the next look, at most a few seconds.
    fn look(&mut self) -> Result<Look, Trouble>;

    /// When the picture of the last look was taken.
    fn taken(&self) -> Instant {
        Instant::now()
    }

    /// How sure it was of a face, 0 to 1.
    fn sure(&self) -> f32 {
        1.0
    }

    fn format(&self) -> Format {
        Format::default()
    }

    /// The direction from the face to the source in the source's frame, at the last look.
    fn toward(&self) -> [f32; 3] {
        [0.0, 1.0, 0.0]
    }

    /// What the source at work is called, if it has a name.
    fn name(&self) -> Option<String> {
        None
    }
}

/// What a source saw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Look {
    Head(Turn),
    Nobody,
}

/// Why a source does not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    NoCamera,
    /// The one chosen is not there.
    Gone,
    /// Another program films with it.
    Busy,
    /// The system does not let klang near it.
    Denied,
    /// It sends no pictures klang can read.
    Unfit,
    Failed(String),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Trouble::NoCamera => write!(f, "no camera found"),
            Trouble::Gone => write!(f, "the chosen camera is not connected"),
            Trouble::Busy => write!(f, "another program is using the camera"),
            Trouble::Denied => write!(f, "no access to the camera"),
            Trouble::Unfit => write!(f, "the camera sends no pictures in YUYV"),
            Trouble::Failed(why) => write!(f, "the camera failed: {why}"),
        }
    }
}

/// How following goes.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum State {
    #[default]
    Opening,
    /// The head is seen, turned so.
    Seen(Head),
    /// The source works and sees no head: the music goes to the front.
    Lost,
    /// Tried again every few seconds.
    Failed(Trouble),
}

/// Follows the head from `start` until it is dropped; the camera is on so long.
pub struct Tracker(Arc<Shared>);

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// What there is to choose from, known once the source was opened.
    cameras: Mutex<Vec<String>>,
    front: Mutex<Option<Turn>>,
    measured: Mutex<Option<Head>>,
    /// Who asked for every look.
    looks: Mutex<Option<Sender<Glance>>>,
    /// "Front is here" was asked and is not done yet.
    centre: AtomicBool,
    /// A front handed over and not taken yet; none inside: find it again.
    handed: Mutex<Option<Option<Turn>>>,
    /// The name of the camera at work.
    camera: Mutex<Option<String>>,
    /// Held while the head is told: after the end nothing is.
    ended: Mutex<bool>,
}

impl Tracker {
    /// `camera` is the name of the one to use, none any; `turned` gets the head about 30 times
    /// a second, on the tracker's thread. `front` is where an earlier one had the front; none:
    /// where the head looks at first.
    pub fn start(
        source: Source,
        camera: Option<String>,
        front: Option<Turn>,
        turned: impl Fn(Head) + Send + 'static,
    ) -> Tracker {
        let open = move || -> Result<Box<dyn Sensor>, Trouble> {
            match source {
                Source::Webcam => Ok(Box::new(Webcam::open(camera.as_deref())?)),
            }
        };
        Tracker::with(open, front, turned)
    }

    fn with(
        open: impl Fn() -> Result<Box<dyn Sensor>, Trouble> + Send + 'static,
        front: Option<Turn>,
        turned: impl Fn(Head) + Send + 'static,
    ) -> Tracker {
        Tracker::listing(webcam::names, open, front, turned)
    }

    /// [`Tracker::with`], and where the cameras' names come from.
    fn listing(
        list: impl Fn() -> Vec<String> + Send + 'static,
        open: impl Fn() -> Result<Box<dyn Sensor>, Trouble> + Send + 'static,
        front: Option<Turn>,
        turned: impl Fn(Head) + Send + 'static,
    ) -> Tracker {
        let shared = Arc::new(Shared::default());
        // Held from the start: one that ends before its first look hands it on.
        keep(&shared.front, front);
        let run = Run {
            shared: shared.clone(),
            follow: Follow::from(front),
            began: Instant::now(),
            turned,
        };
        let begun = std::thread::Builder::new()
            .name("klang-head".into())
            .spawn(move || run.run(list, open));
        if let Err(why) = begun {
            log::warn!("head: {why}");
        }
        Tracker(shared)
    }

    /// Where the head looks now is the front.
    pub fn centre(&self) {
        self.0.centre.store(true, Ordering::Relaxed);
    }

    /// `front` is the front from now on; none: where the head looks calmly next.
    pub fn set_front(&self, front: Option<Turn>) {
        keep(&self.0.handed, Some(front));
    }

    /// The name of the camera at work; none until it is open.
    pub fn camera(&self) -> Option<String> {
        held(&self.0.camera)
    }

    pub fn state(&self) -> State {
        held(&self.0.state)
    }

    /// Where the front is, for a later tracker of the same source.
    pub fn front(&self) -> Option<Turn> {
        held(&self.0.front)
    }

    /// The head as the last look read it, before it is steadied into what `turned` gets: for
    /// trying the camera (example `head`). None without a face or a front.
    pub fn measured(&self) -> Option<Head> {
        held(&self.0.measured)
    }

    /// Every look from now on, in order, with its times and angles: for recording what a real
    /// camera gives (example `head --record`). The last one to ask gets them.
    pub fn looks(&self) -> Receiver<Glance> {
        let (told, looks) = mpsc::channel();
        keep(&self.0.looks, Some(told));
        looks
    }

    /// The names of the cameras there are; empty until the source was opened.
    pub fn cameras(&self) -> Vec<String> {
        held(&self.0.cameras)
    }
}

impl Drop for Tracker {
    /// Nothing is told any more; the camera goes off with its next picture. Never waits.
    fn drop(&mut self) {
        *self.0.ended.lock().unwrap_or_else(PoisonError::into_inner) = true;
    }
}

fn held<T: Clone + Default>(cell: &Mutex<T>) -> T {
    cell.lock().map(|held| held.clone()).unwrap_or_default()
}

fn keep<T>(cell: &Mutex<T>, value: T) {
    if let Ok(mut held) = cell.lock() {
        *held = value;
    }
}

/// The tracker's thread.
struct Run<T: Fn(Head)> {
    shared: Arc<Shared>,
    follow: Follow,
    began: Instant,
    turned: T,
}

impl<T: Fn(Head)> Run<T> {
    fn run(
        mut self,
        list: impl Fn() -> Vec<String>,
        open: impl Fn() -> Result<Box<dyn Sensor>, Trouble>,
    ) {
        let mut before = None;
        while !self.ended() {
            // A source that panics (a driver may, or the listing) has failed like any other:
            // its camera goes off as it unwinds, and it is tried again.
            let tried = panic::catch_unwind(AssertUnwindSafe(|| {
                keep(&self.shared.cameras, list());
                self.attempt(&open)
            }));
            let trouble = tried.unwrap_or_else(|_| Some(Trouble::Failed(CRASHED.into())));
            if let Some(trouble) = trouble {
                // Once, not at every try.
                if before.as_ref() != Some(&trouble) {
                    log::warn!("head: {trouble}");
                    before = Some(trouble.clone());
                }
                keep(&self.shared.state, State::Failed(trouble));
                self.rest();
            }
        }
    }

    /// Opens the source and watches it; why that ended, none as it was told to.
    fn attempt(&mut self, open: &impl Fn() -> Result<Box<dyn Sensor>, Trouble>) -> Option<Trouble> {
        let sensor = match open() {
            Ok(sensor) => sensor,
            Err(trouble) => return Some(trouble),
        };

        // From here on a camera is on.
        keep(&self.shared.camera, sensor.name());
        keep(&self.shared.state, State::Opening);
        self.watch(sensor)
    }

    /// Looks until it is told to end (none) or the source fails.
    fn watch(&mut self, mut sensor: Box<dyn Sensor>) -> Option<Trouble> {
        while !self.ended() {
            let turn = match sensor.look() {
                Ok(Look::Head(turn)) => Some(turn),
                Ok(Look::Nobody) => None,
                Err(trouble) => return Some(trouble),
            };
            let taken = sensor.taken();
            let head = self.step(turn, taken.elapsed().as_secs_f64(), sensor.sure());
            self.tell_look(&*sensor, taken, turn, head);
            keep(
                &self.shared.state,
                match turn {
                    Some(_) => State::Seen(head),
                    None => State::Lost,
                },
            );
        }
        None
    }

    /// Without a source for a while: the music goes back to the front.
    fn rest(&mut self) {
        let until = Instant::now() + RETRY;
        while !self.ended() && Instant::now() < until {
            self.step(None, 0.0, 0.0);
            std::thread::sleep(STEP);
        }
    }

    fn tell_look(&self, sensor: &dyn Sensor, taken: Instant, turn: Option<Turn>, heard: Head) {
        let Ok(looks) = self.shared.looks.lock() else {
            return;
        };
        let Some(looks) = looks.as_ref() else {
            return;
        };
        // One who no longer listens misses nothing.
        let _ = looks.send(Glance {
            taken: taken.saturating_duration_since(self.began).as_secs_f64(),
            done: self.began.elapsed().as_secs_f64(),
            camera: turn.map(Turn::head),
            measured: self.follow.measured(),
            sure: sensor.sure(),
            toward: sensor.toward(),
            heard,
            format: sensor.format(),
        });
    }

    fn step(&mut self, turn: Option<Turn>, age: f64, sure: f32) -> Head {
        let handed = self
            .shared
            .handed
            .lock()
            .ok()
            .and_then(|mut handed| handed.take());
        if let Some(front) = handed {
            self.follow = Follow::from(front);
        }
        if self.shared.centre.swap(false, Ordering::Relaxed) {
            self.follow.centre();
        }
        let now = self.began.elapsed().as_secs_f64();
        let head = self.follow.step_aged(now, age, turn, sure);
        let ended = self.shared.ended.lock();
        let ended = ended.unwrap_or_else(PoisonError::into_inner);
        if !*ended {
            (self.turned)(head);
        }
        drop(ended);
        keep(&self.shared.front, self.follow.front());
        keep(&self.shared.measured, self.follow.measured());
        head
    }

    fn ended(&self) -> bool {
        let ended = self.shared.ended.lock();
        *ended.unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;
    use crate::turn::tests::turned;

    /// Sees a head turned by 0°, then by 40°, and breaks after so many looks.
    struct Acted {
        looks: usize,
        breaks: usize,
    }

    impl Sensor for Acted {
        fn look(&mut self) -> Result<Look, Trouble> {
            std::thread::sleep(Duration::from_millis(5));
            self.looks += 1;
            if self.looks > self.breaks {
                return Err(Trouble::Busy);
            }
            let yaw = if self.looks < 200 { 0.0 } else { 40.0 };
            Ok(Look::Head(turned(yaw, 0.0, 0.0)))
        }
    }

    fn wait(what: &str, done: impl Fn() -> bool) {
        let until = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < until, "waited in vain: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_head_is_told_and_nothing_after_the_end() {
        let told = Arc::new(Mutex::new(Vec::new()));
        let heads = told.clone();
        let open = || -> Result<Box<dyn Sensor>, Trouble> {
            Ok(Box::new(Acted {
                looks: 0,
                breaks: usize::MAX,
            }))
        };
        let tracker = Tracker::with(open, None, move |head| heads.lock().unwrap().push(head));
        let at = |head: Head, degrees: f32| (head.yaw.to_degrees() - degrees).abs() < 1.0;
        wait(
            "the turn",
            || matches!(tracker.state(), State::Seen(head) if at(head, 40.0)),
        );

        // The front is there now.
        let before = tracker.front();
        assert!(before.is_some());
        tracker.centre();
        wait(
            "the new front",
            || matches!(tracker.state(), State::Seen(head) if at(head, 0.0)),
        );

        assert_ne!(tracker.front(), before);

        drop(tracker);
        let count = told.lock().unwrap().len();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(told.lock().unwrap().len(), count);
    }

    /// What `head --record` writes: every look in order, with when it was taken and done.
    #[test]
    fn every_look_is_handed_to_who_asks() {
        let open = || -> Result<Box<dyn Sensor>, Trouble> {
            Ok(Box::new(Acted {
                looks: 0,
                breaks: usize::MAX,
            }))
        };
        let tracker = Tracker::with(open, None, |_| {});
        let looks = tracker.looks();
        let mut before = 0.0;
        for _ in 0..10 {
            let look = looks.recv_timeout(Duration::from_secs(20)).expect("a look");
            assert!(look.taken >= before && look.done >= look.taken, "{look:?}");
            assert!(look.camera.is_some(), "{look:?}");
            before = look.taken;
        }
    }

    /// A camera that sends nothing is on all the same, each time it is tried.
    #[test]
    fn a_source_tried_again_is_said_to_be_on() {
        struct Mute(bool);
        impl Sensor for Mute {
            fn look(&mut self) -> Result<Look, Trouble> {
                let wait = if self.0 { 10 } else { 2000 };
                std::thread::sleep(Duration::from_millis(wait));
                Err(Trouble::Busy)
            }
        }
        let tries = AtomicUsize::new(0);
        let open = move || -> Result<Box<dyn Sensor>, Trouble> {
            Ok(Box::new(Mute(tries.fetch_add(1, Ordering::Relaxed) == 0)))
        };
        let tracker = Tracker::with(open, None, |_| {});
        wait("the trouble", || {
            tracker.state() == State::Failed(Trouble::Busy)
        });
        let until = Instant::now() + RETRY + Duration::from_secs(1);
        while tracker.state() != State::Opening {
            assert!(Instant::now() < until, "on, and said to have failed");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Keeps the warnings that name [`MARK`].
    struct Warnings(AtomicUsize);

    const MARK: &str = "a trouble told but once";
    static WARNINGS: Warnings = Warnings(AtomicUsize::new(0));

    impl log::Log for Warnings {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }

        fn log(&self, record: &log::Record) {
            if record.args().to_string().contains(MARK) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        fn flush(&self) {}
    }

    #[test]
    fn a_trouble_that_stays_is_logged_once() {
        log::set_logger(&WARNINGS).expect("the only logger of these tests");
        log::set_max_level(log::LevelFilter::Warn);
        let tries = Arc::new(AtomicUsize::new(0));
        let count = tries.clone();
        let open = move || -> Result<Box<dyn Sensor>, Trouble> {
            count.fetch_add(1, Ordering::Relaxed);
            Err(Trouble::Failed(MARK.into()))
        };
        let _tracker = Tracker::with(open, None, |_| {});
        wait("a second try", || tries.load(Ordering::Relaxed) > 1);
        assert_eq!(WARNINGS.0.load(Ordering::Relaxed), 1, "a line at every try");
    }

    #[test]
    fn the_front_handed_on_is_kept_before_the_first_look() {
        let open = || -> Result<Box<dyn Sensor>, Trouble> {
            std::thread::sleep(Duration::from_millis(500));
            Err(Trouble::Busy)
        };
        let tracker = Tracker::with(open, Some(Turn::NONE), |_| {});
        assert_eq!(tracker.front(), Some(Turn::NONE));
    }

    #[test]
    fn a_source_that_panics_is_said_to_have_failed_and_tried_again() {
        struct Crashes;
        impl Sensor for Crashes {
            fn look(&mut self) -> Result<Look, Trouble> {
                panic!("as a driver may");
            }
        }
        let opened = Arc::new(AtomicUsize::new(0));
        let count = opened.clone();
        let open = move || -> Result<Box<dyn Sensor>, Trouble> {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(Crashes))
        };
        let tracker = Tracker::with(open, None, |_| {});
        wait("the failure", || {
            matches!(tracker.state(), State::Failed(Trouble::Failed(_)))
        });
        wait("a second try", || opened.load(Ordering::Relaxed) > 1);
    }

    #[test]
    fn a_listing_that_panics_is_said_to_have_failed_too() {
        let list = || -> Vec<String> { panic!("as v4l may") };
        let open = || -> Result<Box<dyn Sensor>, Trouble> { Err(Trouble::NoCamera) };
        let tracker = Tracker::listing(list, open, None, |_| {});
        wait("the failure", || {
            tracker.state() == State::Failed(Trouble::Failed(CRASHED.into()))
        });
    }

    /// A kept front handed to a running tracker: a camera 40° aside, a head turned 30°.
    #[test]
    fn a_front_handed_over_holds_at_once() {
        struct Aside;
        impl Sensor for Aside {
            fn look(&mut self) -> Result<Look, Trouble> {
                std::thread::sleep(Duration::from_millis(5));
                let camera = turned(40.0, 0.0, 0.0);
                Ok(Look::Head(camera.after(turned(30.0, 0.0, 0.0))))
            }
            fn name(&self) -> Option<String> {
                Some("Aside".into())
            }
        }
        let open = || -> Result<Box<dyn Sensor>, Trouble> { Ok(Box::new(Aside)) };
        let tracker = Tracker::with(open, None, |_| {});
        wait("the camera", || {
            tracker.camera().as_deref() == Some("Aside")
        });
        tracker.set_front(Some(turned(40.0, 0.0, 0.0)));
        wait(
            "the turn",
            || matches!(tracker.state(), State::Seen(head) if (head.yaw.to_degrees() - 30.0).abs() < 1.0),
        );

        // Forgotten: the front is found where the head looks.
        tracker.set_front(None);
        wait(
            "a new front",
            || matches!(tracker.state(), State::Seen(head) if head.yaw.abs() < 0.01),
        );
    }

    #[test]
    fn a_source_that_breaks_says_why_and_rests() {
        let opened = Arc::new(AtomicUsize::new(0));
        let count = opened.clone();
        let open = move || -> Result<Box<dyn Sensor>, Trouble> {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(Acted {
                looks: 0,
                breaks: 3,
            }))
        };
        let tracker = Tracker::with(open, None, |_| {});
        wait("the trouble", || {
            tracker.state() == State::Failed(Trouble::Busy)
        });
        assert_eq!(opened.load(Ordering::Relaxed), 1, "tried again at once");
    }
}
