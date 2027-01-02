//! The mists go on with the track and the wind: nowhere do they begin again.

use super::track::{Line, Motion, Stop};
use super::world::Kind;
use super::{DRAUGHT, Ride, Scene};
use crate::air::Air;
use crate::gpu::Gpu;
use crate::quality::Quality;
use crate::sound::Ear;
use crate::stage::{Now, Stage};
use crate::still::still;

const SIZE: [u32; 2] = [960, 540];
/// A pixel changed by more steps of a byte than this shows.
const SHOWS: u8 = 4;
/// Pixels that may change in a step beyond those of a step anywhere.
const SLACK: usize = (SIZE[0] * SIZE[1]) as usize / 1000;
/// Metres of a step, along the track or of the wind: next to nothing changes in one.
const STEP: f64 = 0.01;
/// Seconds in which the wind goes as far.
const TICK: f32 = STEP as f32 / DRAUGHT;

/// A ride through `kind` that stands.
fn standing(kind: Kind) -> Ride {
    let stop = Stop {
        key: 0,
        kind,
        dawn: Default::default(),
    };
    let mut ride = Ride {
        motion: Motion::Full,
        line: Line {
            stops: vec![stop],
            current: Some(0),
            running: false,
            ..Default::default()
        },
        ..Default::default()
    };
    ride.step(0.0, &Ear::default().sound);
    ride
}

/// The picture of the ride where it begins, in `air`: only the air differs between two.
fn shot(gpu: &Gpu, stage: &mut Stage, ride: &mut Ride, air: Air) -> Vec<u8> {
    let sound = Ear::default().sound;
    (ride.track.at, ride.time) = (0.0, 10.0);
    let mut setting = ride.step(0.0, &sound);
    // The ride's far haze stays.
    setting.air = Air {
        haze: setting.air.haze,
        ..air
    };
    let now = Now {
        props: ride.props(),
        setting: &setting,
        sound: &sound,
        time: ride.time(),
    };
    let view = ride.view(SIZE[0] as f32 / SIZE[1] as f32);
    let mut pictures = still(gpu, stage, &[view], SIZE, &now).expect("a picture");
    pictures.remove(0)
}

/// The air `at` metres of track.
fn along(ride: &mut Ride, at: f64) -> Air {
    (ride.track.at, ride.wind) = (at, 0.0);
    ride.air(&Ear::default().sound)
}

/// The air just before and just after the wind has gone `to` metres.
fn blown(ride: &mut Ride, to: f32) -> [Air; 2] {
    ride.track.at = 0.0;
    ride.wind = f64::from(to) - STEP / 2.0;
    let before = ride.air(&Ear::default().sound);
    ride.step(TICK, &Ear::default().sound);
    [before, ride.air(&Ear::default().sound)]
}

fn changed(a: &[u8], b: &[u8]) -> usize {
    let pixels = a.chunks(4).zip(b.chunks(4));
    let shows = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > SHOWS);
    pixels.filter(shows).count()
}

#[test]
fn the_mists_never_begin_again() {
    crate::turn::wait();
    let gpu = match Gpu::own() {
        Ok(gpu) => gpu,
        Err(_) if std::env::var("KLANG_NO_VULKAN").is_ok_and(|v| v == "skip") => return,
        Err(why) => panic!("no Vulkan: {why}"),
    };
    let mut wrong = Vec::new();
    for kind in [Kind::City, Kind::Coast] {
        let mut ride = standing(kind);
        let mut stage =
            Stage::new(&gpu, &ride, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        let mut apart = |ride: &mut Ride, [a, b]: [Air; 2]| {
            let before = shot(&gpu, &mut stage, ride, a);
            changed(&before, &shot(&gpu, &mut stage, ride, b))
        };

        let steps = [4095.75, 4096.0, 500_000.0].map(|to| {
            let airs = [along(&mut ride, to - STEP), along(&mut ride, to)];
            apart(&mut ride, airs)
        });
        let winds = [4095.0, 4096.0].map(|to| {
            let airs = blown(&mut ride, to);
            apart(&mut ride, airs)
        });

        let [usual, turned, far] = steps;
        let [blowing, round] = winds;
        for (name, much, usual) in [
            ("4096 m", turned, usual),
            ("500 km", far, usual),
            ("8192 s", round, blowing),
        ] {
            if much > usual + SLACK {
                wrong.push(format!("{kind:?} at {name}: {much}, usually {usual}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
