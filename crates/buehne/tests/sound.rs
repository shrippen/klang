//! Every world shows what is heard: a standing picture of it in silence against the same
//! moment with only one thing of the sound: a part of the spectrum, the beat, a hit, the
//! song's course, its colour or its mood. And what a lamp answers, its mirror answers too.
// A test that shows what it measured (`--nocapture`).
#![allow(clippy::print_stderr)]

mod common;

use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;

use common::{FRAME, gpu, luminance, riding, shoot};
use klang_buehne::glam::{Quat, Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::{Here, Kind};
use klang_buehne::scene::{Scene, Setting, Water};
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [480, 270];
/// Frames heard before the picture: the envelopes stand, the trace has filled with a second
/// and a half of it, and the last frame falls on a beat.
const HEARD: i32 = 121;
/// The last frames on which a value that the ear would have to earn is held: a second.
const HELD: i32 = 60;
/// Frames from beat to beat: two a second.
const BEAT: i32 = 30;
/// A pixel counts as changed when a colour moves by this many of 255 steps: well above the
/// grain of the development (±1.5 steps), and seen when two pictures are flipped.
const STEP: u8 = 8;
/// The share of the window that must change: half a percent, in 4K a patch of about
/// 130 by 130 pixels. Less is not something a viewer notices while music plays.
const SHARE: f32 = 0.005;
/// The share for what is large in music: bass, beat and drop. 2 percent.
const WIDE: f32 = 0.02;
/// A hit of the bass is brief, and the city shows it least: 1 percent. On NVIDIA 1.66 %; with
/// its answer to the hit taken out 0.03 %.
const CITY_HIT: f32 = 0.01;
/// The part of the middle window that only the world fills (and the pane before it): above
/// table and lamp, between the curtains. Corners on the wall, in metres.
const WINDOW: [Vec3; 2] = [vec3(-1.45, 0.7, -1.8), vec3(1.45, -0.4, -1.8)];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Only {
    Silence,
    Bass,
    Mids,
    Highs,
    Beat,
    BassHit,
    MidHit,
    HighHit,
    Calm,
    Build,
    Drop,
    Dark,
    Bright,
    Rough,
    Cold,
    Warm,
    Empty,
    Full,
}

impl Only {
    /// What the picture with this is held against: silence, or the other end.
    fn against(self) -> Self {
        match self {
            Only::Bright => Only::Dark,
            Only::Warm => Only::Cold,
            Only::Full => Only::Empty,
            _ => Only::Silence,
        }
    }

    /// The share of the window it must change in this world.
    fn share(self, kind: Kind) -> f32 {
        match self {
            Only::BassHit if kind == Kind::City => CITY_HIT,
            Only::Bass | Only::BassHit | Only::Beat | Only::Drop => WIDE,
            _ => SHARE,
        }
    }

    /// Sets what comes from the ear's judgement rather than from what it is told. Silence is
    /// calm to the ear, so every picture but the calm one is held at not calm: else the
    /// spectrum's cases would also show the calm going.
    fn force(self, sound: &mut Sound) {
        sound.calm = 0.0;
        match self {
            Only::BassHit => sound.onset[0] = 1.0,
            Only::MidHit => sound.onset[1] = 1.0,
            Only::HighHit => sound.onset[2] = 1.0,
            Only::Calm => sound.calm = 1.0,
            Only::Build => sound.build = 1.0,
            Only::Drop => sound.drop = 1.0,
            Only::Dark => sound.bright = 0.0,
            Only::Bright => sound.bright = 1.0,
            Only::Rough => sound.rough = 1.0,
            Only::Cold => sound.mood.valence = 0.0,
            Only::Warm => sound.mood.valence = 1.0,
            Only::Empty => sound.mood.energy = 0.0,
            Only::Full => sound.mood.energy = 1.0,
            _ => {}
        }
    }
}

/// Music of which only `only` is there: its own part of the spectrum comes with it.
fn heard(only: Only, frame: i32) -> Heard {
    let mut heard = Heard {
        running: true,
        ..Default::default()
    };
    let third = BANDS.div_ceil(3);
    let bands = match only {
        Only::Beat => {
            heard.beats = frame / BEAT;
            return heard;
        }
        Only::Bass => {
            heard.low = 1.0;
            0..third
        }
        Only::Mids => {
            heard.mid = 1.0;
            third..2 * third
        }
        Only::Highs => {
            heard.high = 1.0;
            2 * third..BANDS
        }
        _ => return heard,
    };
    heard.bands[bands].fill(1.0);
    heard
}

/// The window of `kind` after hearing `only`: its pixels.
fn window(gpu: &Gpu, kind: Kind, only: Only) -> Vec<u8> {
    // The picture stands, so that only the sound tells the pictures apart.
    let mut ride = riding(kind, Motion::Reduced);
    let mut stage = Stage::new(gpu, &ride, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    for frame in 0..HEARD {
        ear.hear(&heard(only, frame), FRAME);
        if frame >= HEARD - HELD {
            only.force(&mut ear.sound);
        }
        // The last frame is stepped by the picture.
        if frame < HEARD - 1 {
            ride.step(FRAME, &ear.sound);
        }
    }
    let picture = shoot(gpu, &mut stage, &mut ride, &ear.sound, SIZE);
    cut(&ride, &picture)
}

fn cut(ride: &Ride, picture: &[u8]) -> Vec<u8> {
    let view = ride.view(SIZE[0] as f32 / SIZE[1] as f32);
    let [[left, top], [right, bottom]] = WINDOW.map(|at| {
        let p = view.matrix().project_point3(at);
        let x = (p.x * 0.5 + 0.5) * SIZE[0] as f32;
        let y = (0.5 - p.y * 0.5) * SIZE[1] as f32;
        [x as usize, y as usize]
    });
    (top..bottom)
        .flat_map(|y| {
            let row = y * SIZE[0] as usize;
            picture[(row + left) * 4..(row + right) * 4].to_vec()
        })
        .collect()
}

fn shows(kind: Kind, only: Only) {
    let Some(gpu) = gpu() else { return };
    let still = window(&gpu, kind, only.against());
    let moved = window(&gpu, kind, only);
    let changed = |(a, b): &(&[u8; 4], &[u8; 4])| (0..3).any(|c| a[c].abs_diff(b[c]) >= STEP);
    let pairs = still
        .as_chunks::<4>()
        .0
        .iter()
        .zip(moved.as_chunks::<4>().0);
    let share = pairs.filter(changed).count() as f32 / (still.len() / 4) as f32;
    eprintln!("{kind:?} {only:?}: {:.2} % of the window", share * 100.0);
    assert!(
        share >= only.share(kind),
        "{kind:?} does not show {only:?}: {:.2} % of the window changed",
        share * 100.0
    );
}

macro_rules! shows {
    ($($world:ident: $kind:ident { $($name:ident: $only:ident,)* })*) => {
        $(
            mod $world {
                use super::{Kind, Only, shows};

                $(
                    #[test]
                    fn $name() {
                        shows(Kind::$kind, Only::$only);
                    }
                )*
            }
        )*
    };
}

macro_rules! worlds {
    ($($world:ident: $kind:ident;)*) => {
        shows! {
            $($world: $kind {
                bass: Bass,
                mids: Mids,
                highs: Highs,
                beat: Beat,
                bass_hit: BassHit,
                mid_hit: MidHit,
                high_hit: HighHit,
                calm: Calm,
                build: Build,
                drop_: Drop,
                brightness: Bright,
                roughness: Rough,
                warmth: Warm,
                fulness: Full,
            })*
        }

        /// A world without its line below would go unchecked.
        #[test]
        fn every_world_is_checked() {
            assert_eq!([$(Kind::$kind),*].as_slice(), Kind::ALL.as_slice());
        }
    };
}

worlds! {
    city: City;
    mine: Mine;
    hole: Hole;
    coast: Coast;
}

/// From one lantern of the city's street to the next, and the road's height.
const LANTERNS: f32 = 21.0;
const ROAD: f32 = -7.0;

/// The ride without its lamps and sparks: what is left of a hit is the surfaces' own.
struct Unlit(Ride);

impl Scene for Unlit {
    fn shader(&self) -> Cow<'static, str> {
        self.0.shader()
    }

    fn props(&self) -> &Props {
        self.0.props()
    }

    fn waters(&self) -> &[Water] {
        self.0.waters()
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let mut setting = self.0.step(seconds, sound);
        setting.lamps.clear();
        setting.sparks = 0;
        setting
    }
}

/// Straight down onto the street, two lanterns to each side.
fn above() -> View {
    View {
        at: vec3(0.0, 10.0, -8.0),
        turned: Quat::from_rotation_x(-FRAC_PI_2),
        lens: Lens::even(1.35, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// The road from above on the `beat`th beat with a bass hit of `hit`, and how far the
/// train is (within the track's period).
fn road(gpu: &Gpu, beat: f32, hit: f32) -> (Vec<u8>, f32) {
    let mut scene = Unlit(riding(Kind::City, Motion::Reduced));
    let mut stage = Stage::new(gpu, &scene, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let mut sound = Ear::default().sound;
    sound.count = beat;
    sound.onset[0] = hit;

    let setting = scene.step(FRAME, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: scene.0.time(),
    };
    let mut pictures = still(gpu, &mut stage, &[above()], SIZE, &now).expect("a picture");
    (pictures.remove(0), setting.own[0].x)
}

/// Mean luminance of the road before the lantern `x` metres from the train, clear of the
/// cars' lanes and the bulb above.
fn puddle(picture: &[u8], x: f32) -> f32 {
    let seen = above().matrix();
    let pixel = |at: Vec3| {
        let p = seen.project_point3(at);
        let column = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as usize;
        let row = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as usize;
        (row * SIZE[0] as usize + column) * 4
    };
    let patch: Vec<u8> = (-30..=30)
        .flat_map(|i| (0..=40).map(move |k| vec3(x + i as f32 * 0.1, ROAD, -10.0 + k as f32 * 0.1)))
        .flat_map(|at| picture[pixel(at)..][..4].to_vec())
        .collect();
    luminance(&patch)
}

/// A hit of the bass shines in the puddle under the lanterns whose turn it is (`Here`), and
/// not under their neighbours, which duck.
#[test]
fn the_puddle_answers_with_its_lantern() {
    let Some(gpu) = gpu() else { return };
    for beat in [0.0, 1.0] {
        let (quiet, at) = road(&gpu, beat, 0.0);
        let (struck, _) = road(&gpu, beat, 1.0);
        let mut sound = Ear::default().sound;
        sound.count = beat;
        let here = Here {
            at: f64::from(at),
            time: 0.0,
            sound: &sound,
            glory: 0.0,
            dawns: Default::default(),
        };

        // The lantern nearest to the train and its neighbour towards the train's other side.
        let near = (at / LANTERNS).floor();
        let x = (near + 0.5) * LANTERNS - at;
        let next = if x > 0.0 { -1.0 } else { 1.0 };
        let both = [(near, x), (near + next, x + next * LANTERNS)];
        let [own, other] = if here.takes_turn(near) {
            both
        } else {
            [both[1], both[0]]
        };

        let rise = |(_, x): (f32, f32)| puddle(&struck, x) - puddle(&quiet, x);
        let (own, other) = (rise(own), rise(other));
        eprintln!("beat {beat}: under its turn {own:.5}, beside {other:.5}");
        assert!(
            own > 0.005 && own > 4.0 * other,
            "beat {beat}: the puddle's answer: {own:.5} under its turn, {other:.5} beside"
        );
    }
}
