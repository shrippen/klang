//! When the listener's head is followed, and by what: only where it is heard, and with a
//! camera only while music plays.
//!
//! ```text
//!  settings, engine ─▶ Heeding ─ starts, ends ─▶ Tracker ── head, 30 a second ──▶ engine
//!  the window's wishes ─┘ test, calibrate          (eyes.rs)      (middle.rs)
//! ```

use std::time::{Duration, Instant};

use klang_dsp::{Hearing, Layout};
use klang_engine::{Listener, Status as EngineStatus};
use klang_head::Turn;

use crate::settings::{HeadTracking, Middle, Settings};
use crate::{Command, Event, HeadState, Transport};

mod eyes;
mod middle;

#[cfg(any(test, feature = "demo"))]
pub(crate) use eyes::made_up;
pub(crate) use eyes::{Cameras, Turned, Watching, cameras};
pub use middle::Calibrating;
use middle::{Calibration, Step, Way};

/// How long the camera stays on after the music: a pause to talk to someone, or the moment
/// between two songs, does not switch it off and on.
const LINGER: Duration = Duration::from_secs(10);
/// A test without music switches the camera off after this.
const TRIAL: Duration = Duration::from_secs(120);
/// The longest music holds a test where the head turns nothing one hears.
const UNHEARD: Duration = Duration::from_secs(600);
/// How long the way a calibration ended is told.
const NOTICE: Duration = Duration::from_secs(10);

/// What the person asks of the head tracking beside switching it on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadWish {
    /// Watch the head, also with no music and while following is off.
    Test,
    /// The test and calibrating are over.
    Done,
    /// Find the middle, with a countdown.
    Calibrate,
    /// Forget the middle of the camera.
    Reset,
}

/// What a camera changes in the settings: its middle, set or taken out, or itself as the one
/// to look through.
pub(super) enum Change {
    Set(String, Middle),
    Forget(String),
    Keep(String),
}

impl Change {
    pub(super) fn make(&self, head: &mut HeadTracking) {
        match self {
            Change::Set(camera, middle) => {
                head.middles.insert(camera.clone(), *middle);
            }
            Change::Forget(camera) => {
                head.middles.remove(camera);
            }
            Change::Keep(camera) => head.camera = Some(camera.clone()),
        }
    }
}

/// Whether the music stays in the room while the head turns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeadStatus {
    pub heed: Heed,
    /// The cameras to choose from; known once one was looked for.
    pub cameras: Vec<String>,
    /// The name of the camera at work, or that was last.
    pub camera: Option<String>,
    /// Where that camera stands from the middle set for it: degrees to the right, and up.
    pub middle: Option<(f32, f32)>,
    /// A test is on.
    pub test: bool,
    /// The head turns what is heard.
    pub heard: bool,
    pub calibration: Option<Calibrating>,
}

impl HeadStatus {
    /// The camera is on, or about to be.
    pub fn films(&self) -> bool {
        matches!(
            self.heed,
            Heed::Follows(HeadState::Opening | HeadState::Seen(_) | HeadState::Lost)
        )
    }
}

/// What becomes of the listener's head.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Heed {
    /// The settings do not ask for it.
    #[default]
    Off,
    /// Only headphones, in stereo at 44.1 or 48 kHz, can hold the music in the room.
    Unheard,
    /// Nothing plays: the camera is off.
    Rests,
    /// The source is at work.
    Follows(HeadState),
}

pub(super) struct Heeding {
    listener: Listener,
    turned: Turned,
    cameras_of: Cameras,
    /// The source at work, and what it was started for.
    tracker: Option<Running>,
    /// Where the front was as the last tracker ended.
    front: Option<Front>,
    /// When music was last heard.
    heard: Option<Instant>,
    /// Without a tracker.
    idle: Heed,
    cameras: Vec<String>,
    /// The name of the camera that was at work last.
    used: Option<String>,
    /// The setting as of the last tick.
    asked: HeadTracking,
    /// The test under way.
    trial: Option<Trial>,
    calibration: Option<Calibration>,
    /// Where calibrating is, or how the last one ended, and since when.
    calibrating: Option<(Calibrating, Instant)>,
}

struct Running {
    of: HeadTracking,
    eyes: Box<dyn Watching>,
    /// The camera whose front the tracker was handed; none until it has a name.
    camera: Option<String>,
}

/// A front, what its tracker was started for, and the camera that saw it.
struct Front {
    of: HeadTracking,
    camera: Option<String>,
    turn: Turn,
}

#[derive(Clone, Copy)]
struct Trial {
    began: Instant,
    /// When music last played during it, or it began.
    music: Instant,
}

/// The same camera, so the same tracker.
fn same_camera(a: &HeadTracking, b: &HeadTracking) -> bool {
    a.source == b.source && a.camera == b.camera
}

/// What the settings and the engine ask for.
#[derive(Debug, PartialEq)]
enum Wanted {
    Off,
    Unheard,
    /// The music is held in the room; whether it plays.
    Room {
        plays: bool,
    },
}

/// A turning head turns what is heard: headphones, at a rate and in a layout that can.
fn audible(settings: &Settings, engine: &EngineStatus) -> bool {
    settings.dsp.hearing == Hearing::Headphones
        && engine.binaural
        && engine.layout == Layout::Stereo
}

fn wanted(settings: &Settings, engine: &EngineStatus) -> Wanted {
    match (settings.head.follow, audible(settings, engine)) {
        (false, _) => Wanted::Off,
        (true, false) => Wanted::Unheard,
        (true, true) => Wanted::Room {
            plays: plays(engine),
        },
    }
}

impl Heeding {
    pub(super) fn new(listener: Listener, taps: Taps) -> Heeding {
        let Taps { turned, cameras } = taps;
        Heeding {
            listener,
            turned,
            cameras_of: cameras,
            tracker: None,
            front: None,
            heard: None,
            idle: Heed::Off,
            cameras: Vec::new(),
            used: None,
            asked: HeadTracking::default(),
            trial: None,
            calibration: None,
            calibrating: None,
        }
    }

    /// Starts and ends the tracker as things stand at `now`; a middle it found then.
    pub(super) fn tick(
        &mut self,
        settings: &Settings,
        engine: &EngineStatus,
        now: Instant,
    ) -> Option<Change> {
        self.asked.clone_from(&settings.head);
        let tried = self.expire(settings, engine, now);
        // A test or calibrating follows the head as if it were asked for.
        let wanted = match tried {
            true => {
                let mut settings = settings.clone();
                settings.head.follow = true;
                wanted(&settings, engine)
            }
            false => wanted(settings, engine),
        };

        let room = matches!(wanted, Wanted::Room { .. });
        self.turned.hold(&self.listener, room);
        match wanted {
            Wanted::Room { plays: true } => self.heard = Some(now),
            Wanted::Room { .. } => {}
            _ => self.heard = None,
        }
        let lingers = self.heard.is_some_and(|heard| now - heard < LINGER);
        if !tried && !(room && lingers) {
            self.idle = match wanted {
                Wanted::Off => Heed::Off,
                Wanted::Unheard => Heed::Unheard,
                Wanted::Room { .. } => Heed::Rests,
            };
            // "Front is here" holds no camera and waits for none.
            self.calibration = None;
            self.end();
            if wanted == Wanted::Off {
                self.front = None;
            }
            return None;
        }

        self.start(&settings.head);
        self.hand_front(&settings.head);
        let kept = self.keep_camera(&settings.head);
        kept.or_else(|| self.calibrate(now))
    }

    /// A wish of the person; what it changes in the settings at once.
    pub(super) fn wish(&mut self, wish: HeadWish, now: Instant) -> Option<Change> {
        match wish {
            HeadWish::Test => {
                if self.calibration.is_none() {
                    self.calibrating = None;
                }
                self.trial = Some(Trial {
                    began: now,
                    music: now,
                })
            }
            HeadWish::Done => {
                self.trial = None;
                (self.calibration, self.calibrating) = (None, None);
            }
            HeadWish::Calibrate => {
                self.calibration = Some(Calibration::new(Way::Guided, now));
                self.calibrating = Some((Calibrating::Countdown(3), now));
            }
            HeadWish::Reset => return self.forget(),
        }
        None
    }

    /// "Front is here": the next face is the middle; nothing while no head is followed.
    /// A middle being set with the countdown is left to finish.
    pub(super) fn centre(&mut self) {
        let guided = self.calibration.as_ref();
        if guided.is_some_and(|how| how.way == Way::Guided) {
            return;
        }
        if self.tracker.is_some() {
            self.calibration = Some(Calibration::new(Way::AtOnce, Instant::now()));
            self.calibrating = None;
        }
    }

    pub(super) fn status(&mut self) -> HeadStatus {
        let heed = match &self.tracker {
            Some(running) => {
                let cameras = running.eyes.cameras();
                if !cameras.is_empty() {
                    self.cameras = cameras;
                }
                if let Some(camera) = running.eyes.camera() {
                    self.used = Some(camera);
                }
                Heed::Follows(running.eyes.state())
            }
            None => self.idle.clone(),
        };
        let camera = self.camera();
        let middle = camera
            .as_ref()
            .and_then(|camera| self.asked.middles.get(camera));
        HeadStatus {
            heed,
            cameras: self.cameras.clone(),
            middle: middle.map(|middle| (middle.yaw, middle.pitch)),
            camera,
            test: self.trial.is_some(),
            heard: self.tracker.is_some() && self.turned.held(),
            calibration: self.calibrating.as_ref().map(|(how, _)| how.clone()),
        }
    }

    /// The camera the middle is kept for: at work, chosen, or the last one; else the only one
    /// that has a middle.
    fn camera(&self) -> Option<String> {
        let at_work = self
            .tracker
            .as_ref()
            .and_then(|running| running.eyes.camera());
        let only = || match self.asked.middles.len() {
            1 => self.asked.middles.keys().next().cloned(),
            _ => None,
        };
        at_work
            .or_else(|| self.asked.camera.clone())
            .or_else(|| self.used.clone())
            .or_else(only)
    }

    /// Everything but following that keeps the camera on, each with its end; whether any
    /// still does. This is the one place for it.
    ///
    /// ```text
    ///  following        10 s after the music (`LINGER`, in `tick`)
    ///  test             2 min without music; 10 min with it, unless followed on headphones
    ///  speakers         test and calibrating end at once
    ///  calibrating      15 s for a first look, then 4 s (`middle.rs`)
    ///  "Front is here"  never holds it; given up after 5 s (`middle.rs`)
    /// ```
    fn expire(&mut self, settings: &Settings, engine: &EngineStatus, now: Instant) -> bool {
        // On speakers no camera runs, whatever was asked.
        if settings.dsp.hearing == Hearing::Speakers {
            (self.trial, self.calibration, self.calibrating) = (None, None, None);
        }
        let music = plays(engine);
        let heard = settings.head.follow && audible(settings, engine);
        // How the last calibrating ended is not told for ever; why the camera failed stays
        // until something new is asked.
        let told = |how: &Calibrating| {
            matches!(
                how,
                Calibrating::Done | Calibrating::Moved | Calibrating::Unseen
            )
        };
        if self.calibrating.as_ref().is_some_and(|(how, since)| {
            told(how) && now.saturating_duration_since(*since) >= NOTICE
        }) {
            self.calibrating = None;
        }
        if let Some(trial) = &mut self.trial {
            if music {
                trial.music = now;
            }
            let silent = now.saturating_duration_since(trial.music) >= TRIAL;
            let unheard = !heard && now.saturating_duration_since(trial.began) >= UNHEARD;
            if silent || unheard {
                // Calibrating has ends of its own and goes on to them.
                self.trial = None;
            }
        }
        let guided = self.calibration.as_ref();
        self.trial.is_some() || guided.is_some_and(|how| how.way == Way::Guided)
    }

    fn start(&mut self, asked: &HeadTracking) {
        let same = |running: &Running| same_camera(&running.of, asked);
        if self.tracker.as_ref().is_some_and(same) {
            return;
        }
        self.end();
        let (listener, turned) = (self.listener.clone(), self.turned.clone());
        let told = Box::new(move |head| turned.tell(&listener, head));
        let eyes = (self.cameras_of)(asked.source, asked.camera.clone(), told);
        self.tracker = Some(Running {
            of: asked.clone(),
            eyes,
            camera: None,
        });
    }

    /// With none chosen, the first camera at work becomes the chosen one: after that no other
    /// films unasked, whatever is plugged in or comes first.
    fn keep_camera(&mut self, asked: &HeadTracking) -> Option<Change> {
        let running = self.tracker.as_mut().filter(|_| asked.camera.is_none())?;
        let camera = running.eyes.camera().filter(|name| !name.is_empty())?;
        running.of.camera = Some(camera.clone());
        Some(Change::Keep(camera))
    }

    /// Hands the camera at work the middle kept for it, else where it last had the front.
    /// The tracker may take another camera by itself: that one is handed its own.
    fn hand_front(&mut self, asked: &HeadTracking) {
        let Some(running) = &self.tracker else {
            return;
        };
        let name = running.eyes.camera().or_else(|| asked.camera.clone());
        if name.is_none() || name == running.camera {
            return;
        }
        let changed = running.camera.is_some();
        let kept = name.as_ref().and_then(|name| asked.middles.get(name));
        let kept = kept.map(|middle| {
            let [w, x, y, z] = middle.front;
            Turn::of(w, x, y, z)
        });
        let front = kept.or_else(|| self.front_for(asked, &name));
        if let Some(running) = &mut self.tracker {
            // After a change, also none: the old camera's front is nothing to this one.
            if front.is_some() || changed {
                running.eyes.set_front(front);
            }
            running.camera = name;
        }
    }

    /// Takes the looks of the source and carries calibrating on.
    fn calibrate(&mut self, now: Instant) -> Option<Change> {
        let running = self.tracker.as_mut()?;
        let looks = running.eyes.looks();
        let calibration = self.calibration.as_mut()?;
        let guided = calibration.way == Way::Guided;
        let step = match running.eyes.state() {
            HeadState::Failed(why) => Step::Ended(Calibrating::Failed(Some(why))),
            _ => calibration.step(now, looks),
        };
        match step {
            Step::Going(how) => self.calibrating = guided.then_some((how, now)),
            Step::Ended(how) => {
                self.calibrating = Some((how, now));
                self.calibration = None;
            }
            Step::Found(front, middle) => {
                let camera = running
                    .eyes
                    .camera()
                    .or_else(|| running.of.camera.clone())?;
                running.eyes.set_front(Some(front));
                running.camera = Some(camera.clone());
                self.calibrating = guided.then_some((Calibrating::Done, now));
                self.calibration = None;
                return Some(Change::Set(camera, middle));
            }
        }
        None
    }

    fn forget(&mut self) -> Option<Change> {
        (self.calibration, self.calibrating) = (None, None);
        let camera = self.camera()?;
        self.front = None;
        if let Some(running) = &mut self.tracker {
            running.eyes.set_front(None);
        }
        Some(Change::Forget(camera))
    }

    /// Where the front was the last time, seen by the same camera: another one stands elsewhere.
    fn front_for(&self, asked: &HeadTracking, camera: &Option<String>) -> Option<Turn> {
        let front = self.front.as_ref()?;
        (same_camera(&front.of, asked) && front.camera == *camera).then_some(front.turn)
    }

    /// Ends the tracker, if there is one.
    fn end(&mut self) {
        let Some(running) = self.tracker.take() else {
            return;
        };
        // One that got no front leaves the remembered one.
        if let Some(turn) = running.eyes.front() {
            self.front = Some(Front {
                of: running.of,
                camera: running.camera,
                turn,
            });
        }
        drop(running.eyes);
        self.turned.unwatched(&self.listener);
    }
}

impl crate::Player {
    /// Where the head looks now is the front; nothing while it is not followed.
    pub fn centre_head(&self) {
        self.send(Command::Transport(Transport::CentreHead));
    }

    /// Tries the head tracking, calibrates its middle, or ends either.
    pub fn head(&self, wish: HeadWish) {
        self.send(Command::Transport(Transport::Head(wish)));
    }

    /// How the music is turned by the head now; none while it is not followed. Changes some
    /// thirty times a second, unlike [`Player::status`].
    pub fn head_now(&self) -> Option<klang_dsp::Head> {
        self.turned.now()
    }
}

impl super::Runner {
    /// Puts a camera's new middle into the settings, and has them saved.
    pub(super) fn head_wish(&mut self, wish: HeadWish) {
        let change = self.heeding.wish(wish, Instant::now());
        self.keep_middle(change);
    }

    pub(super) fn head_tick(&mut self, engine: &EngineStatus) {
        let change = self.heeding.tick(&self.applied, engine, Instant::now());
        self.keep_middle(change);
    }

    fn keep_middle(&mut self, change: Option<Change>) {
        let Some(change) = change else {
            return;
        };
        change.make(&mut self.applied.head);
        self.parts
            .settings
            .edit(|settings| change.make(&mut settings.head));
        let _ = self.wires.events.send(Event::HeadMiddle);
    }
}

/// What the head is followed with: where its turn is written, for who reads it fast, and
/// the cameras.
#[derive(Clone)]
pub(crate) struct Taps {
    pub(crate) turned: Turned,
    pub(crate) cameras: Cameras,
}

impl Taps {
    pub(crate) fn new(cameras: Cameras) -> Taps {
        Taps {
            turned: Turned::default(),
            cameras,
        }
    }
}

/// Music is heard: without an output, or while a stream has nothing, it is not.
fn plays(engine: &EngineStatus) -> bool {
    engine.playing.is_some() && !engine.paused && !engine.waiting && engine.output.is_some()
}
#[cfg(test)]
mod tests {
    use klang_engine::{Format, Held, Opened, Sharing};

    use super::*;

    fn asked() -> Settings {
        let mut settings = Settings::default();
        settings.head.follow = true;
        settings.dsp.hearing = Hearing::Headphones;
        settings
    }

    fn speaker() -> Opened {
        Opened {
            id: "alsa:null".into(),
            held: Held::Asked,
            sharing: Sharing::Shared,
            rate: 48_000,
            format: Format::F32,
        }
    }

    fn playing() -> EngineStatus {
        EngineStatus {
            playing: Some("a".into()),
            binaural: true,
            output: Some(speaker()),
            ..EngineStatus::default()
        }
    }

    #[test]
    fn nothing_is_followed_unasked() {
        let mut settings = asked();
        settings.head = HeadTracking::default();
        assert_eq!(wanted(&settings, &playing()), Wanted::Off);
        assert_eq!(wanted(&asked(), &playing()), Wanted::Room { plays: true });
    }

    #[test]
    fn a_head_is_followed_only_where_it_is_heard() {
        let mut speakers = asked();
        speakers.dsp.hearing = Hearing::Speakers;
        assert_eq!(wanted(&speakers, &playing()), Wanted::Unheard);

        let high_rate = EngineStatus {
            binaural: false,
            ..playing()
        };
        let surround = EngineStatus {
            layout: Layout::Surround51,
            ..playing()
        };
        assert_eq!(wanted(&asked(), &high_rate), Wanted::Unheard);
        assert_eq!(wanted(&asked(), &surround), Wanted::Unheard);
    }

    #[test]
    fn the_camera_rests_where_nothing_is_to_be_heard() {
        let no_output = EngineStatus {
            output: None,
            ..playing()
        };
        let starved = EngineStatus {
            waiting: true,
            ..playing()
        };
        for status in [no_output, starved] {
            assert_eq!(wanted(&asked(), &status), Wanted::Room { plays: false });
        }
    }

    /// Ends as a tracker for `asked` does, with the front there.
    fn once_followed(asked: &HeadTracking) -> Heeding {
        let engine = klang_engine::Engine::offline(Default::default(), 48_000);
        let mut heeding = Heeding::new(engine.listener(), Taps::new(made_up()));
        heeding.front = Some(Front {
            of: asked.clone(),
            camera: None,
            turn: Turn::NONE,
        });
        heeding
    }

    #[test]
    fn the_front_outlives_a_song_that_cannot_be_held() {
        let settings = asked();
        let mut heeding = once_followed(&settings.head);
        let high_rate = EngineStatus {
            binaural: false,
            ..playing()
        };
        heeding.tick(&settings, &high_rate, Instant::now());
        assert_eq!(heeding.front_for(&settings.head, &None), Some(Turn::NONE));
        // Switched off, it is forgotten.
        heeding.tick(&Settings::default(), &playing(), Instant::now());
        assert_eq!(heeding.front_for(&settings.head, &None), None);
    }

    #[test]
    fn another_camera_has_another_front() {
        let first = asked().head;
        let heeding = once_followed(&first);
        let other = HeadTracking {
            camera: Some("B".into()),
            ..first.clone()
        };
        assert_eq!(heeding.front_for(&first, &None), Some(Turn::NONE));
        assert_eq!(heeding.front_for(&other, &None), None);
    }

    /// No camera is asked for in silence, so this test opens none.
    #[test]
    fn in_silence_the_camera_is_off() {
        let engine = klang_engine::Engine::offline(Default::default(), 48_000);
        let mut heeding = Heeding::new(engine.listener(), Taps::new(made_up()));
        let paused = EngineStatus {
            paused: true,
            ..playing()
        };
        for status in [
            &paused,
            &EngineStatus {
                playing: None,
                ..playing()
            },
        ] {
            heeding.tick(&asked(), status, Instant::now());
            assert_eq!(heeding.status().heed, Heed::Rests);
            assert!(heeding.tracker.is_none());
        }
        heeding.tick(&Settings::default(), &playing(), Instant::now());
        assert_eq!(heeding.status().heed, Heed::Off);
    }
}

#[cfg(test)]
#[path = "heed/tests.rs"]
mod tries;
