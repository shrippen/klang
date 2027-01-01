//! The ground keeps off the train and the track.

use glam::{Vec2, Vec3, vec2, vec3};

use super::terrain::{BED, height};
use super::track::{GAUGE, frame};
use super::train::{APART, cars};
use super::way::Way;
use super::{Alps, EYE};
use crate::gpu::Gpu;
use crate::quality::Quality;
use crate::route::tests::courses;
use crate::route::{End, plan};
use crate::scene::Scene;
use crate::sound::Ear;
use crate::stage::Stage;

/// The carriage's corners from the eyes: floor and wall, and the room behind.
const LOWEST: f32 = -1.72;
const NEAREST: [f32; 2] = [-1.9, 1.6];
const ALONG: [f32; 3] = [-10.5, 0.0, 10.5];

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
            for u in [0.0, 0.5] {
                let at = pair[0].at.lerp(pair[1].at, u);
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

/// In the air, too, the cars stay coupled.
#[test]
fn the_cars_stay_coupled() {
    for (name, course) in courses::all() {
        let leg = plan(&course, &End::start(0.0), 1);
        let way = Way::new(&leg);
        let mut t = 10.0;
        while t < way.seconds {
            let at = cars(&way, t).map(|car| Vec3::from(car.translation));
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
