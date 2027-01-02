//! The ground keeps off the train and the track.

use std::time::Duration;

use std::borrow::Cow;

use glam::{DVec3, Quat, Vec2, Vec3, vec2, vec3};

use super::terrain::{BED, height};
use super::track::{GAUGE, frame};
use super::train::{APART, cars};
use super::way::Way;
use super::{Alps, Camera, EYE, GRID};
use crate::gpu::Gpu;
use crate::grain::Grain;
use crate::land::Land;
use crate::props::Props;
use crate::quality::Quality;
use crate::route::tests::courses;
use crate::route::{Course, End, LOUD_RATE, Leg, plan};
use crate::scene::{Scene, Setting};
use crate::sound::{Ear, Sound};
use crate::stage::{Now, Stage};
use crate::still::still;
use crate::view::{Lens, View};

/// The carriage's corners from the eyes: floor and wall, and the room behind.
const LOWEST: f32 = -1.72;
const NEAREST: [f32; 2] = [-1.9, 1.6];
const ALONG: [f32; 3] = [-10.5, 0.0, 10.5];
const SIZE: [u32; 2] = [640, 360];
/// A channel that differs by more is seen to differ.
const NOTICED: u8 = 12;

fn under(way: &Way, at: glam::Vec3) -> f32 {
    at.y - height(way, vec2(at.x, at.z))
}

#[test]
fn the_ground_stays_under_the_train() {
    for (name, course) in courses::all() {
        let leg = plan(&course, &End::start(0.0), 1);
        let way = Way::new(&leg);
        let mut t = 0.0;
        while t < leg.seconds() {
            let now = leg.at(t);
            let car = frame(now.at.as_vec3(), now.heading, now.pitch, now.bank);
            for z in [-GAUGE, GAUGE] {
                let foot = car.transform_point3(vec3(0.0, -0.14, z));
                let room = under(&way, foot);
                assert!(room > 0.0, "{name} at {t:.1} s: {room} under the rail {z}");
            }
            for x in ALONG {
                for z in NEAREST {
                    let corner = car.transform_point3(vec3(x, EYE + LOWEST, z));
                    let room = under(&way, corner);
                    assert!(room > 0.0, "{name} at {t:.1} s: {room} under ({x}, {z})");
                }
            }
            t += 0.25;
        }
    }
}

#[test]
fn the_ground_stays_under_the_rails() {
    for (name, course) in courses::all() {
        let way = Way::new(&plan(&course, &End::start(0.0), 1));
        for (i, pair) in way.nodes().windows(2).enumerate() {
            for u in [0.0_f64, 0.5] {
                let at = pair[0].at.lerp(pair[1].at, u).as_vec3();
                let right = Vec2::from_angle(pair[0].heading).perp();
                for z in [-2.4, 0.0, 2.4] {
                    let side = right * z;
                    let h = height(&way, vec2(at.x, at.z) + side);
                    assert!(
                        h <= at.y - BED + 0.08,
                        "{name} node {i}: ground {h} over rails at {} ({z} off)",
                        at.y
                    );
                }
            }
        }
    }
}

/// The shader of the alps, its parts put together, is one the card takes.
#[test]
fn the_stage_is_built() {
    crate::turn::wait();
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let (_, course) = courses::all().swap_remove(0);
    let alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let stage = Stage::new(&gpu, &alps, Quality::PLAIN);
    assert!(stage.is_ok(), "{:?}", stage.err());
}

#[test]
fn the_ride_goes_on_past_the_first_minute() {
    let (_, course) = courses::all().swap_remove(0);
    let mut alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    alps.seek(90.0);
    assert_eq!(alps.t, 90.0);
    alps.step(1.0, &Ear::default().sound);
    assert_eq!(alps.t, 91.0);
}

/// One picture of the alps once all its land is there.
fn settled(gpu: &Gpu, stage: &mut Stage, alps: &mut Alps, t: f32) -> Vec<u8> {
    let ear = Ear::default();
    let setting = alps.step(0.0, &ear.sound);
    let view = alps.view(SIZE[0] as f32 / SIZE[1] as f32);
    loop {
        let now = Now {
            props: alps.props(),
            setting: &setting,
            sound: &ear.sound,
            time: t,
        };
        let picture = still(gpu, stage, &[view], SIZE, &now).expect("a picture");
        if alps.land().is_some_and(|l| l.complete()) {
            return picture.into_iter().next().expect("one eye");
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// The origin may move between two frames: the picture stays what it was.
#[test]
fn a_moved_origin_shows_the_same_picture() {
    crate::turn::wait();
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let (_, course) = courses::all().swap_remove(3);
    let mut alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let mut stage = Stage::new(&gpu, &alps, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));

    let t = 300.0;
    alps.seek(t);
    alps.step(0.0, &Ear::default().sound);
    let first = alps.origin();
    // One step of the grid towards the train: still near enough to stay.
    let towards = (alps.leg.at(f64::from(t)).at - first).x.signum();
    let second = first + DVec3::X * (GRID * towards);

    for camera in [Camera::Seat, Camera::Outside] {
        alps.camera(camera);
        alps.rebase(first);
        let before = settled(&gpu, &mut stage, &mut alps, t);
        alps.rebase(second);
        let after = settled(&gpu, &mut stage, &mut alps, t);
        assert_eq!(alps.origin(), second);
        let pairs = before.chunks(4).zip(after.chunks(4));
        let off = pairs
            .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > NOTICED))
            .count();
        let most = (SIZE[0] * SIZE[1]) as usize / 100;
        assert!(off < most, "{camera:?}: {off} pixels changed");
    }
}

/// As the ride goes on, the eye moves evenly through the world, also where the origin
/// jumps, and never far from it.
#[test]
fn the_eye_rides_on_without_a_jerk() {
    let (_, course) = courses::all().swap_remove(3);
    let mut alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let ear = Ear::default();
    let frame = 1.0 / 60.0;
    let (mut seen, mut jumps) = (Vec::new(), 0);
    while alps.t < f64::from(alps.seconds() - frame) {
        let origin = alps.origin();
        alps.step(frame, &ear.sound);
        let eye = alps.view(1.0).at;
        assert!(
            eye.x.abs().max(eye.z.abs()) < 1000.0,
            "{eye} from the origin"
        );
        seen.push(alps.origin() + eye.as_dvec3());
        if seen.len() < 3 || alps.origin() == origin {
            continue;
        }
        jumps += 1;
        let [a, b, c] = [
            seen[seen.len() - 3],
            seen[seen.len() - 2],
            seen[seen.len() - 1],
        ];
        let jerk = (c - b - (b - a)).length();
        assert!(jerk < 0.02, "at {:.1} s the eye jerks by {jerk} m", alps.t);
    }
    assert!(jumps > 2, "only {jumps} jumps");
}

/// In the air, too, the cars stay coupled.
#[test]
fn the_cars_stay_coupled() {
    for (name, course) in courses::all() {
        let leg = plan(&course, &End::start(0.0), 1);
        let way = Way::new(&leg);
        let mut t = 10.0;
        while t < way.seconds {
            let at = cars(&way, t, DVec3::ZERO).map(|car| Vec3::from(car.translation));
            for pair in at.windows(2) {
                let apart = pair[0].distance(pair[1]);
                assert!(
                    (apart - APART).abs() < 0.5,
                    "{name} at {t:.1} s: cars {apart} m apart"
                );
            }
            t += 0.25;
        }
    }
}

/// The alps' ground alone: a level meadow, nothing on it and nothing above it.
struct Meadow(Alps, Land);

impl Scene for Meadow {
    fn shader(&self) -> Cow<'static, str> {
        self.0.shader()
    }

    fn props(&self) -> &Props {
        self.0.props()
    }

    fn land(&self) -> Option<&Land> {
        Some(&self.1)
    }

    fn grains(&self) -> &[Grain] {
        self.0.grains()
    }

    // Its shader is built for lit air.
    fn air(&self) -> f32 {
        self.0.air()
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        let mut setting = self.0.step(seconds, sound);
        setting.hidden = u32::MAX;
        setting.lamps.clear();
        // The mist's level far below: clear air.
        setting.own[2].z = -1e4;
        setting
    }
}

/// How alike the fine detail of a picture of `size` is `shift` pixels farther right, -1..1.
fn likeness(picture: &[u8], [wide, high]: [usize; 2], shift: usize) -> f32 {
    /// Pixels to each side whose mean is what is not detail.
    const ABOUT: usize = 12;
    let light: Vec<f32> = picture
        .chunks(4)
        .map(|p| f32::from(p[0]) * 0.3 + f32::from(p[1]) * 0.6 + f32::from(p[2]) * 0.1)
        .collect();
    let detail = |x: usize, y: usize| {
        let (mut sum, mut count) = (0.0, 0.0);
        for v in y - ABOUT..=y + ABOUT {
            for u in x - ABOUT..=x + ABOUT {
                sum += light[v * wide + u];
                count += 1.0;
            }
        }
        light[y * wide + x] - sum / count
    };
    let (mut both, mut here, mut there) = (0.0, 0.0, 0.0);
    for y in ABOUT..high - ABOUT {
        for x in ABOUT..wide - ABOUT - shift {
            let (a, b) = (detail(x, y), detail(x + shift, y));
            both += a * b;
            here += a * a;
            there += b * b;
        }
    }
    both / (here * there).sqrt().max(1e-6)
}

/// Seen from high above, a meadow does not come round again with its widest map.
#[test]
fn the_far_meadows_do_not_repeat() {
    crate::turn::wait();
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let (_, course) = courses::all().swap_remove(0);
    let alps = Alps::new(plan(&course, &End::start(0.0), 1), 0.4);
    let land = Land::new(256.0, 1.0, |_| 0.0, Vec::new());
    let mut meadow = Meadow(alps, land);
    let mut stage = Stage::new(&gpu, &meadow, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));

    // Two pixels a metre, straight down.
    let size = [384u32, 128];
    let height = 300.0_f32;
    let view = View {
        at: vec3(0.0, height, 0.0),
        turned: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        lens: Lens::even(2.0 * (32.0 / height).atan(), 3.0),
    };
    let ear = Ear::default();
    let setting = meadow.step(0.0, &ear.sound);
    let now = Now {
        props: meadow.props(),
        setting: &setting,
        sound: &ear.sound,
        time: 0.0,
    };
    let picture = still(&gpu, &mut stage, &[view], size, &now).expect("a picture");
    let (width, high) = (size[0] as usize, size[1] as usize);
    // As `TURF_FAR` in `alps.wgsl`: 71 metres.
    let again = likeness(&picture[0], [width, high], 142);
    assert!(again < 0.25, "alike by {again} after 71 m");
}

/// Songs of `first` and `second` seconds, and the second's way.
fn after(first: usize, second: usize) -> (Leg, Leg) {
    let course = |seconds: usize| Course {
        loud: vec![0.4; seconds * LOUD_RATE as usize],
        bars: Vec::new(),
        energy: 0.5,
    };
    let one = plan(&course(first), &End::start(0.0), 1);
    let two = plan(&course(second), &one.end(), 2);
    (one, two)
}

#[test]
fn songs_too_short_to_move_still_have_a_way() {
    for (first, second) in [(1, 1), (1, 2), (2, 1), (0, 0)] {
        let (one, two) = after(first, second);
        for leg in [one, two] {
            let way = Way::new(&leg);
            assert!(!way.nodes().is_empty(), "{first} s, {second} s");
        }
    }
}

#[test]
fn the_ride_keeps_time_late_into_a_long_song() {
    let course = Course {
        loud: vec![0.4; 1300 * LOUD_RATE as usize],
        bars: Vec::new(),
        energy: 0.5,
    };
    let mut alps = Alps::new(plan(&course, &End::start(0.0), 1), 1.0);
    alps.seek(1080.0);
    let sound = Ear::default().sound;
    for _ in 0..6000 {
        alps.step(1.0 / 60.0, &sound);
    }
    assert!((alps.t - 1180.0).abs() < 0.01, "{} s", alps.t);
}
