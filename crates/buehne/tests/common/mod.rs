//! What the picture tests share.
// A test that is skipped says why.
#![allow(clippy::print_stderr)]
// Each of them uses a part.
#![allow(dead_code)]

pub mod develop;

#[path = "../../src/turn.rs"]
mod turn;

use std::sync::Arc;

use klang_buehne::gpu::Gpu;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::{Line, Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

/// The variable that lets picture tests pass on a machine without Vulkan.
const NO_VULKAN: &str = "KLANG_NO_VULKAN";

pub const FRAME: f32 = 1.0 / 60.0;
/// The fastest beat tested: more than the three flashes a second allowed.
const BEATS: f32 = 4.0;
/// Frames in a third of a second.
const THIRD: usize = 20;
/// A general flash (WCAG 2.3.1) is a change of at least 0.1 in relative luminance, more than
/// three times a second. Within any third of a second the whole picture may change by a
/// fifth of that: room for what a small or plain test picture leaves out, and a lamp that
/// starts to swing the whole picture shows long before it flashes.
pub const MOST: f32 = 0.02;

/// The card to test on. Without one the test fails, unless `KLANG_NO_VULKAN=skip` is set.
/// A wrong order to the card only costs that order: here it fails the test.
pub fn gpu() -> Option<Gpu> {
    turn::wait();
    strict(Gpu::own())
}

/// As `gpu`, able to count shader runs too.
pub fn gpu_metered() -> Option<Gpu> {
    turn::wait();
    strict(Gpu::own_metered())
}

fn strict(made: Result<Gpu, String>) -> Option<Gpu> {
    match made {
        Ok(gpu) => {
            gpu.device
                .on_uncaptured_error(Arc::new(|error| panic!("{error}")));
            Some(gpu)
        }
        Err(why) if std::env::var(NO_VULKAN).is_ok_and(|v| v == "skip") => {
            eprintln!("skipped, no Vulkan: {why}");
            None
        }
        Err(why) => panic!("no Vulkan: {why} (set {NO_VULKAN}=skip to skip picture tests)"),
    }
}

/// Seconds after which the station the ride begins at lies behind.
const OUT: f32 = 20.0;

/// A ride in the world `kind`, all around, out on the line.
pub fn riding(kind: Kind, motion: Motion) -> Ride {
    let mut ride = boarding(kind, motion);
    for _ in 0..(OUT / FRAME) as u32 {
        ride.step(FRAME, &Ear::default().sound);
    }
    ride
}

/// That ride at its beginning: at a platform, unless motion is reduced.
pub fn boarding(kind: Kind, motion: Motion) -> Ride {
    let mut ride = Ride::default();
    ride.motion = motion;
    ride.line = Line {
        stops: vec![Stop {
            key: 0,
            kind,
            dawn: Default::default(),
        }],
        current: Some(0),
        running: true,
        ..Default::default()
    };
    ride
}

/// A frame further on: the picture, `size` pixels.
pub fn shoot(
    gpu: &Gpu,
    stage: &mut Stage,
    ride: &mut Ride,
    sound: &Sound,
    size: [u32; 2],
) -> Vec<u8> {
    let setting = ride.step(FRAME, sound);
    let now = Now {
        props: ride.props(),
        setting: &setting,
        sound,
        time: ride.time(),
    };
    let view = ride.view(size[0] as f32 / size[1] as f32);
    let mut pictures = still(gpu, stage, &[view], size, &now).expect("a picture");
    pictures.remove(0)
}

/// Everything pulses as hard as it can, `time` seconds into the song.
pub fn pounding(time: f32) -> Heard {
    let hit = (1.0 - (time * BEATS).fract()).powi(3);
    Heard {
        level: 0.2 + 0.8 * hit,
        low: hit,
        mid: hit,
        high: hit,
        beats: (time * BEATS) as i32,
        bands: [hit; BANDS],
        running: true,
    }
}

/// Seconds from one drop to the next in `pound`: more often than any song has them.
const DROPS: f32 = 1.0;

/// Hears `pounding` and strikes all that the ear judges, `time` seconds into the song:
/// hits on every beat, a full build, and drop after drop.
pub fn pound(ear: &mut Ear, time: f32) {
    ear.hear(&pounding(time), FRAME);
    let sound = &mut ear.sound;
    sound.onset = [(1.0 - (time * BEATS).fract()).powi(3); 3];
    sound.build = 1.0;
    // As the ear lets a drop fade.
    sound.drop = (-(time % DROPS) / 0.6).exp();
}

/// Mean relative luminance of a picture, 0 black, 1 white.
pub fn luminance(picture: &[u8]) -> f32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let pixel = |p: &[u8]| 0.2126 * linear(p[0]) + 0.7152 * linear(p[1]) + 0.0722 * linear(p[2]);
    picture
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| pixel(p))
        .sum::<f32>()
        / (picture.len() / 4) as f32
}

/// The most the luminance changes within a third of a second, of one value a frame.
pub fn worst_swing(seen: &[f32]) -> f32 {
    let swing = |third: &[f32]| {
        let most = third.iter().copied().fold(0.0, f32::max);
        most - third.iter().copied().fold(1.0, f32::min)
    };
    seen.windows(THIRD).map(swing).fold(0.0, f32::max)
}
