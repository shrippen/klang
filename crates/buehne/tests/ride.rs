//! The ride, drawn without a window. Runs on any Vulkan driver (`common::gpu`).

mod common;

use common::{FRAME, MOST, boarding, gpu, luminance, pounding, riding, shoot, worst_swing};
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const SIZE: [u32; 2] = [480, 200];

#[test]
fn the_curtains_hang_in_every_world() {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Reduced);
        let mut stage =
            Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        let picture = shoot(&gpu, &mut stage, &mut ride, &Ear::default().sound, SIZE);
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

#[test]
fn a_released_stage_draws_the_same_again() {
    let Some(gpu) = gpu() else { return };
    let mut ride = riding(Kind::Mine, Motion::Reduced);
    let mut stage = Stage::new(&gpu, &ride, Quality::LOW).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    // Two of a standing ride: the second has nothing left to build.
    shoot(&gpu, &mut stage, &mut ride, &sound, SIZE);
    let before = shoot(&gpu, &mut stage, &mut ride, &sound, SIZE);
    stage.release(&gpu);
    let after = shoot(&gpu, &mut stage, &mut ride, &sound, SIZE);
    let off = before
        .iter()
        .zip(&after)
        .filter(|(a, b)| a.abs_diff(**b) > 8);
    assert!(off.count() < before.len() / 100, "another picture");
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

#[test]
fn a_fast_beat_does_not_flash() {
    let Some(gpu) = gpu() else { return };
    // Out on the line, and at the platform a ride begins at.
    let rides =
        Kind::ALL.map(|kind| [riding, boarding].map(|from| (kind, from(kind, Motion::Full))));
    for (i, (kind, mut ride)) in rides.into_iter().flatten().enumerate() {
        let mut stage =
            Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let seen: Vec<f32> = (0..120)
            .map(|frame| {
                ear.hear(&pounding(frame as f32 * FRAME), FRAME);
                luminance(&shoot(&gpu, &mut stage, &mut ride, &ear.sound, SIZE))
            })
            .collect();
        let worst = worst_swing(&seen);
        assert!(
            worst < MOST,
            "ride {i} in {kind:?} jumps by {worst} within a third of a second"
        );
    }
}
