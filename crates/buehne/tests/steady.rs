//! In every world and tier, also far into the ride: a fast beat does not flash, and the same
//! input gives the same picture.

mod common;

use common::{FRAME, MOST, gpu, luminance, pounding, riding, shoot, worst_swing};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::{Motion, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::Stage;

const SIZE: [u32; 2] = [160, 68];
/// Frames ridden before the pictures: a minute.
const FAR: i32 = 3600;
/// Frames watched for flashes: a second, four beats.
const WATCHED: i32 = 60;
/// Frames of the ride compared for sameness, and the one at which the next song begins.
const SAME: i32 = 2400;
const NEXT: i32 = 1200;

fn flashes(quality: Quality) {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Full);
        let mut stage = Stage::new(&gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        for frame in 0..FAR {
            ear.hear(&pounding(frame as f32 * FRAME), FRAME);
            ride.step(FRAME, &ear.sound);
        }
        let seen: Vec<f32> = (FAR..FAR + WATCHED)
            .map(|frame| {
                ear.hear(&pounding(frame as f32 * FRAME), FRAME);
                luminance(&shoot(&gpu, &mut stage, &mut ride, &ear.sound, SIZE))
            })
            .collect();
        let worst = worst_swing(&seen);
        assert!(
            worst < MOST,
            "{kind:?} jumps by {worst} within a third of a second"
        );
    }
}

/// The picture after a ride from `kind` on to the next world, and the platform between.
fn ridden(gpu: &Gpu, kind: Kind, quality: Quality) -> Vec<u8> {
    let next = Kind::ALL[(kind as usize + 1) % Kind::ALL.len()];
    let mut ride = riding(kind, Motion::Full);
    ride.line.stops.push(Stop { key: 1, kind: next });
    let mut stage = Stage::new(gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    for frame in 0..SAME {
        if frame == NEXT {
            ride.line.current = Some(1);
        }
        ear.hear(&pounding(frame as f32 * FRAME), FRAME);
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
