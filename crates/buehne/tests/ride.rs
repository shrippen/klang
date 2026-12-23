//! The ride, drawn without a window. Runs on any Vulkan driver; without one it says so and
//! passes.
// A test that passes without a driver says why.
#![allow(clippy::print_stderr)]

use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::{Line, Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const SIZE: [u32; 2] = [480, 200];

fn gpu() -> Option<Gpu> {
    let gpu = Gpu::own();
    if let Err(why) = &gpu {
        eprintln!("skipped, no Vulkan: {why}");
    }
    gpu.ok()
}

/// A ride in the world `kind`, all around.
fn riding(kind: Kind, motion: Motion) -> Ride {
    let mut ride = Ride::default();
    ride.motion = motion;
    ride.line = Line {
        stops: vec![Stop { key: 0, kind }],
        current: Some(0),
        running: true,
        ..Default::default()
    };
    ride
}

/// A frame further on: the picture.
fn shoot(gpu: &Gpu, stage: &mut Stage, ride: &mut Ride, sound: &Sound) -> Vec<u8> {
    let setting = ride.step(FRAME, sound);
    let now = Now {
        props: ride.props(),
        setting: &setting,
        sound,
        time: ride.time(),
    };
    let view = ride.view(SIZE[0] as f32 / SIZE[1] as f32);
    let mut pictures = still(gpu, stage, &[view], SIZE, &now).expect("a picture");
    pictures.remove(0)
}

#[test]
fn the_curtains_hang_in_every_world() {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Reduced);
        let mut stage =
            Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        let picture = shoot(&gpu, &mut stage, &mut ride, &Ear::default().sound);
        // The curtain right of the middle window, where its red velvet hangs.
        let view = ride.view(SIZE[0] as f32 / SIZE[1] as f32);
        let p = view
            .matrix()
            .project_point3(klang_buehne::glam::vec3(1.8, 0.5, -1.6));
        let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as usize;
        let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as usize;
        // Across a fold or two: red and green summed over a short line of pixels.
        let line = picture[(y * SIZE[0] as usize + x - 4) * 4..][..9 * 4]
            .as_chunks::<4>()
            .0;
        let [r, g] = [0, 1].map(|c| line.iter().map(|p| f32::from(p[c])).sum::<f32>() / 9.0);
        assert!(
            r > 6.0 && r > 3.0 * g,
            "no curtain in {kind:?}: red {r}, green {g}"
        );
    }
}

/// Where the curtain right of the middle window hangs, as parts of the picture.
const CURTAIN: [[f32; 2]; 2] = [[0.81, 0.87], [0.1, 0.92]];

/// Single pixels far brighter than all around them: a surface gone wrong at its edge.
#[test]
fn the_curtain_has_no_speckles() {
    let Some(gpu) = gpu() else { return };
    let size = [1600, 660];
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Reduced);
        let mut stage =
            Stage::new(&gpu, &ride, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        let setting = ride.step(FRAME, &Ear::default().sound);
        let now = Now {
            props: ride.props(),
            setting: &setting,
            sound: &Ear::default().sound,
            time: ride.time(),
        };
        let view = ride.view(size[0] as f32 / size[1] as f32);
        let picture = still(&gpu, &mut stage, &[view], size, &now).expect("a picture");
        let value = |x: usize, y: usize| {
            let p = &picture[0][(y * size[0] as usize + x) * 4..][..3];
            i32::from(*p.iter().max().expect("three colours"))
        };
        let [[left, right], [top, bottom]] = [
            CURTAIN[0].map(|v| (v * size[0] as f32) as usize),
            CURTAIN[1].map(|v| (v * size[1] as f32) as usize),
        ];
        let speckle = |&(x, y): &(usize, usize)| {
            let around = [
                (0, 1),
                (2, 1),
                (1, 0),
                (1, 2),
                (0, 0),
                (2, 2),
                (0, 2),
                (2, 0),
            ];
            let most = around.map(|(i, j)| value(x + i - 1, y + j - 1));
            value(x, y) > 40 + most.into_iter().max().unwrap_or(0)
        };
        let found: Vec<_> = (left..right)
            .flat_map(|x| (top..bottom).map(move |y| (x, y)))
            .filter(speckle)
            .collect();
        assert!(found.is_empty(), "{kind:?}: speckles at {found:?}");
    }
}

const FRAME: f32 = 1.0 / 60.0;
/// The fastest beat of the test: more than the three flashes a second allowed.
const BEATS: f32 = 4.0;
/// Frames in a third of a second.
const THIRD: usize = 20;
/// A general flash (WCAG 2.3.1) is a change of at least 0.1 in relative luminance, more than
/// three times a second. Within any third of a second the whole picture may change by a
/// fifth of that: room for what the plain quality of this test leaves out (light in the
/// air), and a lamp that starts to swing the whole picture shows long before it flashes.
const MOST: f32 = 0.02;

/// Everything pulses as hard as it can, `time` seconds into the song.
fn pounding(time: f32) -> Heard {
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

/// Mean relative luminance of a picture, 0 black, 1 white.
fn luminance(picture: &[u8]) -> f32 {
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

#[test]
fn a_fast_beat_does_not_flash() {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Full);
        let mut stage =
            Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let seen: Vec<f32> = (0..120)
            .map(|frame| {
                ear.hear(&pounding(frame as f32 * FRAME), FRAME);
                luminance(&shoot(&gpu, &mut stage, &mut ride, &ear.sound))
            })
            .collect();
        let swing = |third: &[f32]| {
            let most = third.iter().copied().fold(0.0, f32::max);
            most - third.iter().copied().fold(1.0, f32::min)
        };
        let worst = seen.windows(THIRD).map(swing).fold(0.0, f32::max);
        assert!(
            worst < MOST,
            "{kind:?} jumps by {worst} within a third of a second"
        );
    }
}
