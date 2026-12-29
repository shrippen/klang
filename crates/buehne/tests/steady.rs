//! In every world and tier, also far into the ride: a fast beat does not flash, and the same
//! input gives the same picture.

// A test that shows what it measured (`--nocapture`).
#![allow(clippy::print_stderr)]

mod common;

use common::{FRAME, MOST, gpu, luminance, pound, riding, shoot, worst_swing};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::{Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::Stage;

const SIZE: [u32; 2] = [160, 68];
/// Frames ridden before the pictures, at several places of the way: after a minute, and
/// every few seconds from there. One place alone misses what is restless elsewhere.
const PLACES: [i32; 6] = [3390, 4020, 4860, 5070, 5280, 5880];
/// Room kept below the limit: the ride looks a little different from every start.
const ROOM: f32 = 0.85;
/// Frames watched for flashes: a second, four beats.
const WATCHED: i32 = 60;
/// Frames of the ride compared for sameness, and the one at which the next song begins.
const SAME: i32 = 2400;
const NEXT: i32 = 1200;

fn flashes(quality: Quality) {
    let Some(gpu) = gpu() else { return };
    let mut restless = Vec::new();
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Full);
        let mut stage = Stage::new(&gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let mut frame = 0;
        let mut seen = Vec::new();
        for place in PLACES {
            while frame < place {
                pound(&mut ear, frame as f32 * FRAME);
                ride.step(FRAME, &ear.sound);
                frame += 1;
            }
            let lights: Vec<f32> = (0..WATCHED)
                .map(|_| {
                    pound(&mut ear, frame as f32 * FRAME);
                    frame += 1;
                    luminance(&shoot(&gpu, &mut stage, &mut ride, &ear.sound, SIZE))
                })
                .collect();
            seen.push(worst_swing(&lights));
        }
        eprintln!("{kind:?} {} {}: {seen:.4?}", quality.scale, quality.samples);
        if seen.iter().any(|&swing| swing >= MOST * ROOM) {
            restless.push(format!("{kind:?}: {seen:.4?}"));
        }
    }
    assert!(
        restless.is_empty(),
        "luminance jumps within a third of a second: {restless:?}"
    );
}

/// The picture after a ride from `kind` on to the next world, and the platform between.
fn ridden(gpu: &Gpu, kind: Kind, quality: Quality) -> Vec<u8> {
    let next = Kind::ALL[(kind as usize + 1) % Kind::ALL.len()];
    let mut ride = riding(kind, Motion::Full);
    ride.line.stops.push(Stop {
        key: 1,
        kind: next,
        dawn: Default::default(),
    });
    let mut stage = Stage::new(gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    for frame in 0..SAME {
        if frame == NEXT {
            ride.line.current = Some(1);
        }
        pound(&mut ear, frame as f32 * FRAME);
        ride.step(FRAME, &ear.sound);
    }
    shoot(gpu, &mut stage, &mut ride, &ear.sound, SIZE)
}

fn repeats(quality: Quality) {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let first = ridden(&gpu, kind, quality);
        let again = ridden(&gpu, kind, quality);
        assert!(first == again, "{kind:?}: the same ride, another picture");
    }
}

macro_rules! tiers {
    ($($tier:ident: $flashes:ident $repeats:ident;)*) => {
        $(
            #[test]
            fn $flashes() {
                flashes(Quality::$tier);
            }

            #[test]
            fn $repeats() {
                repeats(Quality::$tier);
            }
        )*
    };
}

tiers! {
    HIGH: no_flash_in_high high_repeats;
    MIDDLE: no_flash_in_middle middle_repeats;
    LOW: no_flash_in_low low_repeats;
    PLAIN: no_flash_in_plain plain_repeats;
}
