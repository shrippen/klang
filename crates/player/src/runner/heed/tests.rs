//! Tests of the test mode and of finding the middle, with a made-up source: no camera.

use std::sync::{Arc, Mutex};

use klang_dsp::Head;
use klang_engine::{Format, Held, Opened, Sharing};
use klang_head::{Glance, Turn};

use super::*;
use crate::HeadTrouble;

#[derive(Default)]
struct Room {
    /// Sources switched on now, and ever.
    on: usize,
    opened: usize,
    /// What the next call of `looks` gives.
    looks: Vec<Glance>,
    fronts: Vec<Option<Turn>>,
    camera: &'static str,
    /// Why the camera does not work.
    trouble: Option<HeadTrouble>,
}

struct Fake(Arc<Mutex<Room>>);

impl Drop for Fake {
    fn drop(&mut self) {
        self.0.lock().unwrap().on -= 1;
    }
}

impl Watching for Fake {
    fn state(&self) -> HeadState {
        let trouble = self.0.lock().unwrap().trouble.clone();
        trouble.map_or(HeadState::Lost, HeadState::Failed)
    }
    fn cameras(&self) -> Vec<String> {
        vec![self.0.lock().unwrap().camera.into()]
    }
    fn camera(&self) -> Option<String> {
        let name = self.0.lock().unwrap().camera;
        (!name.is_empty()).then(|| name.into())
    }
    fn set_front(&self, front: Option<Turn>) {
        self.0.lock().unwrap().fronts.push(front);
    }
    fn front(&self) -> Option<Turn> {
        None
    }
    fn looks(&mut self) -> Vec<Glance> {
        std::mem::take(&mut self.0.lock().unwrap().looks)
    }
}

struct Rig {
    heeding: Heeding,
    room: Arc<Mutex<Room>>,
    settings: Settings,
    engine: EngineStatus,
    began: Instant,
    _engine: klang_engine::Engine,
}

fn rig() -> Rig {
    let room = Arc::new(Mutex::new(Room {
        camera: "A",
        ..Room::default()
    }));
    let shared = room.clone();
    let cameras: Cameras = Arc::new(move |_, _, _| {
        let mut room = shared.lock().unwrap();
        room.on += 1;
        room.opened += 1;
        Box::new(Fake(shared.clone()))
    });
    let engine = klang_engine::Engine::offline(Default::default(), 48_000);
    let mut settings = Settings::default();
    settings.dsp.hearing = Hearing::Headphones;
    Rig {
        heeding: Heeding::new(engine.listener(), Taps::new(cameras)),
        room,
        settings,
        // Silence.
        engine: EngineStatus {
            binaural: true,
            ..EngineStatus::default()
        },
        began: Instant::now(),
        _engine: engine,
    }
}

impl Rig {
    fn tick(&mut self, ms: u64) {
        let now = self.began + Duration::from_millis(ms);
        if let Some(change) = self.heeding.tick(&self.settings, &self.engine, now) {
            change.make(&mut self.settings.head);
        }
    }

    fn wish(&mut self, wish: HeadWish) {
        if let Some(change) = self.heeding.wish(wish, self.began) {
            change.make(&mut self.settings.head);
        }
    }

    fn on(&self) -> usize {
        self.room.lock().unwrap().on
    }

    fn play(&mut self) {
        self.engine.playing = Some("a".into());
        self.engine.output = Some(Opened {
            id: "alsa:null".into(),
            held: Held::Asked,
            sharing: Sharing::Shared,
            rate: 48_000,
            format: Format::F32,
        });
    }

    /// Calibrates with one look every 100 ms; `yaw` of the face at each, none: no face.
    fn calibrate(&mut self, yaw: impl Fn(u64) -> Option<f32>) -> Option<Calibrating> {
        self.wish(HeadWish::Calibrate);
        for ms in (0..=4200).step_by(100) {
            let head = yaw(ms).map(|yaw| Head {
                yaw: yaw.to_radians(),
                ..Head::default()
            });
            self.room.lock().unwrap().looks = vec![Glance {
                taken: 0.0,
                done: 0.0,
                camera: head,
                measured: None,
                sure: 1.0,
                toward: [0.0, 1.0, 0.0],
                heard: Head::default(),
                format: Default::default(),
            }];
            self.tick(ms);
        }
        self.heeding.status().calibration
    }
}

#[test]
fn a_test_switches_the_camera_on_and_done_off() {
    let mut rig = rig();
    rig.tick(0);
    assert_eq!(rig.on(), 0);

    rig.wish(HeadWish::Test);
    rig.tick(100);
    assert_eq!(
        rig.on(),
        1,
        "off though it is tried: silent and not asked for"
    );
    let status = rig.heeding.status();
    assert!(status.test && status.films() && status.heard);

    rig.wish(HeadWish::Done);
    rig.tick(200);
    assert_eq!(rig.on(), 0);
    assert_eq!(rig.heeding.status().heed, Heed::Off);
}

/// On speakers no camera runs, whatever is asked; switching to them ends what does.
#[test]
fn on_speakers_no_camera_is_on() {
    for wish in [HeadWish::Test, HeadWish::Calibrate] {
        let mut rig = rig();
        rig.settings.dsp.hearing = Hearing::Speakers;
        rig.wish(wish);
        rig.tick(0);
        assert_eq!(rig.on(), 0);
        assert!(!rig.heeding.status().test);
        assert_eq!(rig.heeding.status().calibration, None);

        rig.settings.dsp.hearing = Hearing::Headphones;
        rig.wish(wish);
        rig.tick(100);
        assert_eq!(rig.on(), 1);
        rig.settings.dsp.hearing = Hearing::Speakers;
        rig.tick(200);
        assert_eq!(rig.on(), 0);
        // And back: it was ended, not put aside.
        rig.settings.dsp.hearing = Hearing::Headphones;
        rig.tick(300);
        assert_eq!(rig.on(), 0);
    }
}

#[test]
fn a_test_without_music_ends_after_two_minutes() {
    let mut rig = rig();
    rig.wish(HeadWish::Test);
    rig.tick(0);
    rig.tick(119_000);
    assert_eq!(rig.on(), 1);
    rig.tick(120_000);
    assert_eq!(rig.on(), 0, "still on after two silent minutes");
    assert!(!rig.heeding.status().test);
}

#[test]
fn music_holds_the_test_on() {
    let mut rig = rig();
    rig.wish(HeadWish::Test);
    rig.play();
    rig.tick(0);
    rig.tick(200_000);
    assert_eq!(rig.on(), 1);
}

#[test]
fn a_still_head_gives_the_camera_its_middle() {
    let mut rig = rig();
    let how = rig.calibrate(|_| Some(12.0));
    assert_eq!(how, Some(Calibrating::Done));
    let middle = rig.settings.head.middles.get("A").expect("kept for A");
    assert!(
        (middle.yaw + 12.0).abs() < 0.5,
        "12° to the left: {middle:?}"
    );
    assert_eq!(
        rig.heeding.status().middle.map(|(yaw, _)| yaw.round()),
        Some(-12.0)
    );
    // Over with it, the camera is off.
    rig.tick(4300);
    assert_eq!(rig.on(), 0);
}

#[test]
fn a_head_that_moves_or_is_gone_gives_none() {
    for (yaw, ends) in [
        (
            (|ms| Some(if ms > 3500 { 30.0 } else { 0.0 })) as fn(u64) -> Option<f32>,
            Calibrating::Moved,
        ),
        (|ms| (ms < 2000).then_some(0.0), Calibrating::Unseen),
    ] {
        let mut rig = rig();
        assert_eq!(rig.calibrate(yaw), Some(ends));
        assert!(rig.settings.head.middles.is_empty());
    }
}

#[test]
fn leaving_ends_calibrating_and_the_camera() {
    let mut rig = rig();
    rig.wish(HeadWish::Calibrate);
    rig.tick(0);
    assert_eq!(rig.on(), 1);
    rig.wish(HeadWish::Done);
    rig.tick(100);
    assert_eq!(rig.on(), 0);
    assert_eq!(rig.heeding.status().calibration, None);
}

fn kept(yaw: f32) -> Middle {
    let front = Turn::of_head(Head {
        yaw: yaw.to_radians(),
        ..Head::default()
    });
    Middle {
        front: front.parts(),
        yaw: -yaw,
        pitch: 0.0,
    }
}

#[test]
fn each_camera_gets_its_own_middle_back() {
    let mut rig = rig();
    rig.settings.head.middles.insert("A".into(), kept(10.0));
    rig.settings.head.middles.insert("B".into(), kept(-20.0));
    let front = |rig: &Rig| {
        let fronts = &rig.room.lock().unwrap().fronts;
        fronts.last().copied().flatten().map(Turn::parts)
    };
    rig.wish(HeadWish::Test);
    rig.tick(0);
    assert_eq!(front(&rig), Some(kept(10.0).front));

    rig.room.lock().unwrap().camera = "B";
    rig.settings.head.camera = Some("B".into());
    rig.tick(100);
    assert_eq!(front(&rig), Some(kept(-20.0).front));
}

#[test]
fn front_is_here_keeps_the_next_face() {
    let mut rig = rig();
    rig.settings.head.follow = true;
    rig.play();
    rig.tick(0);
    rig.heeding.centre();
    rig.room.lock().unwrap().looks = vec![Glance {
        taken: 0.0,
        done: 0.0,
        camera: Some(Head {
            yaw: 0.2,
            ..Head::default()
        }),
        measured: None,
        sure: 1.0,
        toward: [0.0, 1.0, 0.0],
        heard: Head::default(),
        format: Default::default(),
    }];
    rig.tick(100);
    let middle = rig.settings.head.middles.get("A").expect("kept");
    assert!((middle.yaw.to_radians() + 0.2).abs() < 0.01, "{middle:?}");
}

#[test]
fn reset_forgets_the_middle() {
    let mut rig = rig();
    rig.settings.head.middles.insert("A".into(), kept(10.0));
    rig.wish(HeadWish::Test);
    rig.tick(0);
    rig.wish(HeadWish::Reset);
    assert!(rig.settings.head.middles.is_empty());
    assert_eq!(rig.room.lock().unwrap().fronts.last(), Some(&None));
}

fn face(yaw: f32) -> Glance {
    Glance {
        taken: 0.0,
        done: 0.0,
        camera: Some(Head {
            yaw,
            ..Head::default()
        }),
        measured: None,
        sure: 1.0,
        toward: [0.0, 1.0, 0.0],
        heard: Head::default(),
        format: Default::default(),
    }
}

/// Followed with music, then paused with the head out of sight, and "Front is here".
fn lost_and_paused() -> Rig {
    let mut rig = rig();
    rig.settings.head.follow = true;
    rig.play();
    rig.tick(0);
    rig.heeding.centre();
    rig.engine.playing = None;
    rig
}

#[test]
fn front_is_here_without_a_head_is_given_up() {
    let mut rig = lost_and_paused();
    for ms in (100..=6000).step_by(100) {
        rig.tick(ms);
    }
    assert_eq!(
        rig.heeding.status().calibration,
        Some(Calibrating::Unseen),
        "not said"
    );

    // A face that comes later, looking anywhere, is no middle.
    rig.room.lock().unwrap().looks = vec![face(0.5)];
    rig.tick(6100);
    assert!(rig.settings.head.middles.is_empty());
}

#[test]
fn front_is_here_holds_no_camera() {
    let mut rig = lost_and_paused();
    // The music's ten seconds, and not one more.
    rig.tick(10_000);
    assert_eq!(rig.on(), 0);
}

/// Every way the camera comes on: without music it is off after two minutes at the latest.
#[test]
fn in_silence_every_reason_ends_within_two_minutes() {
    let follow: fn(&mut Rig) = |rig| {
        rig.settings.head.follow = true;
        rig.play();
        rig.tick(0);
        rig.engine.playing = None;
    };
    let test: fn(&mut Rig) = |rig| rig.wish(HeadWish::Test);
    let calibrate: fn(&mut Rig) = |rig| rig.wish(HeadWish::Calibrate);
    let front: fn(&mut Rig) = |rig| {
        rig.settings.head.follow = true;
        rig.play();
        rig.tick(0);
        rig.heeding.centre();
        rig.engine.playing = None;
    };
    let all: fn(&mut Rig) = |rig| {
        rig.wish(HeadWish::Test);
        rig.tick(0);
        rig.wish(HeadWish::Calibrate);
        rig.heeding.centre();
    };

    for (name, reason) in [
        ("following", follow),
        ("test", test),
        ("calibrating", calibrate),
        ("front is here", front),
        ("all at once", all),
    ] {
        let mut rig = rig();
        reason(&mut rig);
        for ms in (100..=121_000).step_by(1000) {
            rig.tick(ms);
        }
        assert_eq!(rig.on(), 0, "{name}: still on after two silent minutes");
    }
}

/// Music does not hold a test for ever where the head turns nothing one hears.
#[test]
fn music_holds_an_unheard_test_ten_minutes() {
    let off: fn(&mut Rig) = |_| {};
    let heard: fn(&mut Rig) = |rig| rig.settings.head.follow = true;
    let surround: fn(&mut Rig) = |rig| {
        rig.settings.head.follow = true;
        rig.engine.layout = Layout::Surround51;
    };
    // As at 96 kHz.
    let mute: fn(&mut Rig) = |rig| {
        rig.settings.head.follow = true;
        rig.engine.binaural = false;
    };

    for (name, set, left_on) in [
        ("head tracking off", off, 0),
        ("followed on headphones", heard, 1),
        ("surround", surround, 0),
        ("no binaural output", mute, 0),
    ] {
        let mut rig = rig();
        set(&mut rig);
        rig.play();
        rig.wish(HeadWish::Test);
        rig.tick(0);
        rig.tick(599_000);
        assert_eq!(rig.on(), 1, "{name}");
        rig.tick(600_000);
        assert_eq!(rig.on(), left_on, "{name} after ten minutes");
    }
}

/// With no camera chosen the tracker takes the next one that works: its own middle.
#[test]
fn another_first_camera_gets_its_middle() {
    for (kept_for_b, handed) in [
        (Some(kept(0.0)), Some(kept(0.0).front)),
        // None kept: the first calm look.
        (None, None),
    ] {
        let mut rig = rig();
        rig.settings.head.middles.insert("A".into(), kept(40.0));
        if let Some(middle) = kept_for_b {
            rig.settings.head.middles.insert("B".into(), middle);
        }
        rig.wish(HeadWish::Test);
        rig.tick(0);
        rig.room.lock().unwrap().camera = "B";
        rig.tick(100);

        let fronts = rig.room.lock().unwrap().fronts.clone();
        let last = fronts.last().copied().flatten().map(Turn::parts);
        assert_eq!((fronts.len(), last), (2, handed));
    }
}

#[test]
fn front_is_here_leaves_calibrating_alone() {
    let mut rig = rig();
    rig.wish(HeadWish::Calibrate);
    rig.tick(0);
    rig.heeding.centre();
    rig.tick(100);
    assert_eq!(rig.on(), 1, "calibrating was dropped");
    assert_eq!(
        rig.heeding.status().calibration,
        Some(Calibrating::Countdown(3))
    );
}

#[test]
fn a_head_that_was_not_seen_is_not_told_for_ever() {
    let mut rig = lost_and_paused();
    rig.tick(6000);
    assert_eq!(rig.heeding.status().calibration, Some(Calibrating::Unseen));
    rig.tick(20_000);
    assert_eq!(rig.heeding.status().calibration, None);
}

/// Another program holds the camera: no name, no front handed, so none to take back.
#[test]
fn a_camera_that_never_opened_keeps_the_front() {
    let mut rig = rig();
    rig.settings.head.follow = true;
    rig.heeding.front = Some(Front {
        of: rig.settings.head.clone(),
        camera: Some("A".into()),
        turn: Turn::NONE,
    });
    rig.room.lock().unwrap().camera = "";
    rig.play();
    rig.tick(0);
    rig.engine.playing = None;
    rig.tick(20_000);
    assert_eq!(rig.on(), 0);
    assert!(rig.heeding.front.is_some(), "forgotten");
}

/// Setting the middle has ends of its own: the test's does not cut it short.
#[test]
fn calibrating_outlives_the_test() {
    let mut rig = rig();
    rig.wish(HeadWish::Test);
    rig.tick(0);
    let late = rig.began + Duration::from_millis(119_000);
    rig.heeding.wish(HeadWish::Calibrate, late);
    for ms in (119_000..=124_000).step_by(100) {
        rig.room.lock().unwrap().looks = vec![face(0.0)];
        rig.tick(ms);
    }
    assert_eq!(rig.heeding.status().calibration, Some(Calibrating::Done));
    assert!(rig.settings.head.middles.contains_key("A"));
    assert_eq!(rig.on(), 0);
}

#[test]
fn a_camera_that_does_not_work_is_named_until_something_new() {
    let mut rig = rig();
    rig.room.lock().unwrap().trouble = Some(HeadTrouble::Busy);
    rig.wish(HeadWish::Calibrate);
    for ms in [0, 100, 60_000] {
        rig.tick(ms);
    }
    let told = format!("{:?}", rig.heeding.status().calibration);
    assert!(told.contains("Busy"), "{told}");

    rig.wish(HeadWish::Test);
    assert_eq!(rig.heeding.status().calibration, None);
}

/// The one at work first is kept: what is plugged in later, or comes first after a restart,
/// films nobody unasked.
#[test]
fn the_first_camera_is_kept_by_its_name() {
    let mut rig = rig();
    rig.settings.head.follow = true;
    rig.play();
    rig.room.lock().unwrap().camera = "";
    rig.tick(0);
    assert_eq!(rig.settings.head.camera, None);

    rig.room.lock().unwrap().camera = "A";
    rig.tick(100);
    rig.tick(200);
    assert_eq!(rig.settings.head.camera.as_deref(), Some("A"));
    // It films on, and nothing was opened anew.
    assert_eq!((rig.on(), rig.room.lock().unwrap().opened), (1, 1));

    // Another one is asked for: that is opened.
    rig.settings.head.camera = Some("B".into());
    rig.tick(300);
    assert_eq!((rig.on(), rig.room.lock().unwrap().opened), (1, 2));
}
