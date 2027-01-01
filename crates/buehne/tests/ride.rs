//! The ride, drawn without a window. Runs on any Vulkan driver (`common::gpu`).

mod common;
#[path = "../examples/shared/mod.rs"]
mod shared;

use common::{FRAME, MOST, boarding, gpu, luminance, pounding, riding, shoot, worst_swing};
use klang_buehne::glam::{Quat, Vec3, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::pick::{Picker, Ray, Role};
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::{CARRIAGE, Dawn, Kind};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};
use shared::Trip;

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

/// The sea is the coast's alone: elsewhere it is neither drawn nor mirrored.
#[test]
fn the_sea_is_there_only_for_a_coast() {
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Full);
        let dry = ride.step(FRAME, &Ear::default().sound).dry;
        assert_eq!(dry == 0, kind == Kind::Coast, "{kind:?}: {dry}");
    }
}

#[test]
fn each_morning_has_its_own_picture() {
    let Some(gpu) = gpu() else { return };
    let seen = [Dawn::Gold, Dawn::Pastel, Dawn::Clear].map(|dawn| {
        let mut ride = riding(Kind::Coast, Motion::Reduced);
        ride.line.stops[0].dawn = dawn;
        for _ in 0..(8.0 / FRAME) as u32 {
            ride.step(FRAME, &Ear::default().sound);
        }
        let mut stage =
            Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
        shoot(&gpu, &mut stage, &mut ride, &Ear::default().sound, SIZE)
    });
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let apart: u32 = seen[a]
            .iter()
            .zip(&seen[b])
            .map(|(a, b)| u32::from(a.abs_diff(*b)))
            .sum();
        let mean = apart as f32 / seen[a].len() as f32;
        assert!(mean > 3.0, "mornings {a} and {b} look alike: {mean}");
    }
}

/// The light that `developed` (`after.wgsl`) turns into the value `shown`, 0..1.
fn undeveloped(shown: f32) -> f32 {
    let c = shown.powf(2.2);
    let (a, b) = (2.51 - 2.43 * c, 0.03 - 0.59 * c);
    ((b * b + 4.0 * a * 0.14 * c).sqrt() - b) / (2.0 * a)
}

/// The red of the picture around `at`, as light.
fn redness(picture: &[u8], view: &View, size: [u32; 2], at: Vec3) -> f32 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * size[0] as f32) as usize;
    let y = ((0.5 - p.y * 0.5) * size[1] as f32) as usize;
    let around = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y)));
    // The picture's darker corners taken out.
    let off = vec2(p.x, p.y) * 0.5;
    let corner = 1.0 - off.length_squared() * 0.55;
    let red =
        |(x, y)| undeveloped(f32::from(picture[(y * size[0] as usize + x) * 4]) / 255.0 / corner);
    around.map(red).sum::<f32>() / 9.0
}

/// The lamp on the table follows the bass; so does its likeness in the pane.
#[test]
fn the_lamp_in_the_pane_flickers_with_the_lamp() {
    let Some(gpu) = gpu() else { return };
    let mut ride = riding(Kind::Hole, Motion::Reduced);
    let mut stage = Stage::new(&gpu, &ride, Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let size = [960, 400];
    let view = ride.view(2.4);
    // The shade, and where the pane shows it: as far behind the glass as it stands before.
    let shade = vec3(1.08, -0.66, -1.45);
    let likeness = vec3(shade.x, shade.y, 2.0 * PANES - shade.z);
    let mut seen = |low: f32| {
        let sound = Sound {
            low,
            onset: [low, 0.0, 0.0],
            ..Ear::default().sound
        };
        let picture = shoot(&gpu, &mut stage, &mut ride, &sound, size);
        let red = |at| redness(&picture, &view, size, at);
        // Without what lies behind the glass, seen beside it.
        let [left, right] = [-0.2, 0.2].map(|by| red(likeness + Vec3::X * by));
        [red(shade), red(likeness) - (left + right) / 2.0]
    };
    let (quiet, loud) = (seen(0.0), seen(1.0));
    let [lamp, mirrored] = [0, 1].map(|i| loud[i] / quiet[i]);
    assert!(
        (mirrored / lamp - 1.0).abs() < 0.2,
        "the lamp grows {lamp} times as bright, its likeness {mirrored} times"
    );
}

/// Ways to look, spread evenly over all directions.
const LOOKS_AROUND: usize = 20_000;

/// The `i`-th of `LOOKS_AROUND` points of a sphere (Fibonacci's spiral).
fn around(i: usize) -> Vec3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / LOOKS_AROUND as f32;
    let out = (1.0 - y * y).sqrt();
    let turn = i as f32 * 2.399_963;
    vec3(out * turn.cos(), y, out * turn.sin())
}

/// With a headset the passenger looks everywhere: every look ends on the carriage, on a
/// window's pane or on what is solid around it.
#[test]
fn the_carriage_is_closed_all_around() {
    let ride = Ride::default();
    let picker = Picker::new(ride.props());
    let role = |part| {
        if part == CARRIAGE {
            Role::Grab
        } else {
            Role::Pass
        }
    };
    // The head at rest, and as far as a seated one moves it.
    let heads = [
        Vec3::ZERO,
        vec3(-0.4, 0.0, 0.0),
        vec3(0.4, 0.0, 0.0),
        vec3(0.0, 0.3, 0.0),
        vec3(0.0, -0.3, 0.0),
        vec3(0.0, 0.0, -0.3),
        vec3(0.0, 0.0, 0.3),
    ];
    for head in heads {
        let eye = Ride::seat().at + head;
        let open: Vec<Vec3> = (0..LOOKS_AROUND)
            .map(around)
            .filter(|&way| picker.pick(Ray::new(eye, way), 0.0, role).is_none())
            .collect();
        assert!(
            open.is_empty(),
            "head at {head}: {} looks leave the carriage, e.g. {:?}",
            open.len(),
            &open[..open.len().min(4)]
        );
    }
}

/// Where the panes of the windows stand, as in `carriage.rs`.
const PANES: f32 = -1.77;
/// Seconds of `examples/shared` in which the mine falls apart around the train.
const FALLING: [f32; 6] = [76.0, 77.6, 79.0, 80.5, 82.0, 84.0];
const AROUND: [u32; 2] = [160, 160];
/// Pixels beside a pane that are not compared.
const EDGE: usize = 2;

/// Pixels of `view` that show the carriage itself and not what lies behind a pane: none
/// beside a pane either, where the picture's edges are smoothed.
fn indoors(picker: &Picker, view: &View) -> Vec<usize> {
    let [wide, high] = AROUND.map(|side| side as usize);
    let solid: Vec<bool> = (0..wide * high)
        .map(|i| {
            let at = vec2((i % wide) as f32, (i / wide) as f32) + 0.5;
            let ray = view.ray(at / vec2(wide as f32, high as f32));
            let hit = picker.pick(ray, 0.0, |part| {
                if part == CARRIAGE {
                    Role::Grab
                } else {
                    Role::Pass
                }
            });
            hit.is_some_and(|hit| (hit.at().z - PANES).abs() > 0.005)
        })
        .collect();
    let around = |i: usize| {
        let (x, y) = (i % wide, i / wide);
        let rows = y.saturating_sub(EDGE)..(y + EDGE + 1).min(high);
        rows.flat_map(move |v| {
            (x.saturating_sub(EDGE)..(x + EDGE + 1).min(wide)).map(move |u| v * wide + u)
        })
    };
    (0..wide * high)
        .filter(|&i| around(i).all(|n| solid[n]))
        .collect()
}

/// A world that comes apart does so outside: nothing of it shows before the walls.
#[test]
fn no_world_shows_indoors() {
    let Some(gpu) = gpu() else { return };
    let mut stage =
        Stage::new(&gpu, &Ride::default(), Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    let mut trip = Trip::new(&mut stage);
    let picker = Picker::new(trip.ride.props());
    // To the left, the right and down.
    let views = [(1.0, -0.3), (-1.0, -0.3), (0.0, -0.9)].map(|(round, up)| View {
        turned: Quat::from_rotation_y(round) * Quat::from_rotation_x(up),
        lens: Lens::even(1.6, 1.0),
        ..Ride::seat()
    });
    let worlds = Kind::ALL.iter().fold(0, |bits, k| bits | 1 << k.part());
    for second in FALLING {
        let mut setting = trip.to(&mut stage, second);
        // No sun and no bloom: what is outside then changes nothing within.
        setting.sun.colour = Vec3::ZERO;
        setting.bloom = 0.0;
        let mut draw = |hidden: u32| {
            setting.hidden = hidden;
            let now = Now {
                props: trip.ride.props(),
                setting: &setting,
                sound: &trip.ear.sound,
                time: trip.ride.time(),
            };
            still(&gpu, &mut stage, &views, AROUND, &now).expect("pictures")
        };
        let (with, without) = (draw(0), draw(worlds));
        for (i, view) in views.iter().enumerate() {
            let differs = |&p: &usize| {
                let [a, b] = [&with, &without].map(|all| &all[i][p * 4..][..3]);
                a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 24)
            };
            let intruding = indoors(&picker, view).into_iter().filter(differs).count();
            assert!(
                intruding < 20,
                "second {second}, view {i}: {intruding} pixels of a world indoors"
            );
        }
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

/// Levels of 255 a single pixel may stand out by. On NVIDIA a glint on the city's curtain does
/// so by 41, and by 40 without the corners' darkening.
const GLINT: i32 = 45;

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
            value(x, y) > GLINT + most.into_iter().max().unwrap_or(0)
        };
        let found: Vec<_> = (left..right)
            .flat_map(|x| (top..bottom).map(move |y| (x, y)))
            .filter(speckle)
            .collect();
        assert!(found.is_empty(), "{kind:?}: speckles at {found:?}");
    }
}

/// Where the dune grass stands before the window, as parts of the picture.
const TUFTS: [[f32; 2]; 2] = [[0.15, 0.85], [0.62, 0.8]];
/// Levels of 255 a pixel stands out by from all around it to be a dot.
const DOT: i32 = 25;
/// Dots there may be there: tips of blades and glints between them. 1075 with the blades a
/// pixel wide, 3086 without.
const DOTS: usize = 1800;

/// Without smoothed edges a blade thinner than a pixel falls into single bright dots.
#[test]
fn thin_blades_do_not_fall_into_dots() {
    let Some(gpu) = gpu() else { return };
    let size = [1600, 900];
    // The plain tier at the window's own pixels: scaled up, a dot is no single pixel.
    let quality = Quality {
        scale: 1.0,
        ..Quality::PLAIN
    };
    let mut ride = riding(Kind::Coast, Motion::Reduced);
    let mut stage = Stage::new(&gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
    let picture = shoot(&gpu, &mut stage, &mut ride, &Ear::default().sound, size);
    let value = |x: usize, y: usize| {
        let p = &picture[(y * size[0] as usize + x) * 4..][..3];
        i32::from(*p.iter().max().expect("three colours"))
    };
    let [[left, right], [top, bottom]] = [
        TUFTS[0].map(|v| (v * size[0] as f32) as usize),
        TUFTS[1].map(|v| (v * size[1] as f32) as usize),
    ];
    let alone = |&(x, y): &(usize, usize)| {
        let around = (0..9).filter(|&i| i != 4);
        let most = around.map(|i| value(x + i % 3 - 1, y + i / 3 - 1)).max();
        value(x, y) > DOT + most.unwrap_or(0)
    };
    let dots = (left..right)
        .flat_map(|x| (top..bottom).map(move |y| (x, y)))
        .filter(alone)
        .count();
    assert!(dots <= DOTS, "{dots} dots");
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

/// Seconds of a step on the way to where a number starts anew: ever shorter, the last ones
/// are drawn.
const PACES: [f32; 3] = [1.0 / 4.0, 1.0 / 64.0, 1.0 / 1024.0];
/// Steps to there at most, of one pace.
const STEPS: usize = 40_000;
const STRIP: [u32; 2] = [240, 100];
/// Steps drawn after that one.
const AFTER: usize = 8;
/// A change that nobody sees, as `apart` gives it.
const UNSEEN: f32 = 0.1;

/// Mean difference of two pictures, in steps of 256 a colour.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let sum: u32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

/// How much the picture changes from step to step until `number`, which the shader gets,
/// starts anew: in that step, and at most in one shortly before or after.
fn across(
    gpu: &Gpu,
    kind: Kind,
    motion: Motion,
    number: fn(&Setting) -> f32,
    seen: Seen,
) -> (f32, f32) {
    let sound = Ear::default().sound;
    // The ride again from its start, up to the step before the number starts anew.
    let mut way = Vec::new();
    for pace in PACES {
        let mut ride = riding(kind, motion);
        for &(pace, count) in &way {
            (0..count).for_each(|_| drop(ride.step(pace, &sound)));
        }
        let mut last = number(&ride.step(0.0, &sound));
        let anew = (0..STEPS).position(|_| {
            let now = number(&ride.step(pace, &sound));
            now < std::mem::replace(&mut last, now)
        });
        way.push((pace, anew.expect("it starts anew")));
    }

    let mut ride = riding(kind, motion);
    for &(pace, count) in &way[..PACES.len() - 1] {
        (0..count).for_each(|_| drop(ride.step(pace, &sound)));
    }
    let (pace, count) = way[PACES.len() - 1];
    let mut stage = Stage::new(gpu, &ride, Quality::LOW).unwrap_or_else(|why| panic!("{why}"));
    let mut picture = |seconds: f32| {
        let setting = ride.step(seconds, &sound);
        let now = Now {
            props: ride.props(),
            setting: &setting,
            sound: &sound,
            // The same film grain in every picture.
            time: 0.0,
        };
        still(gpu, &mut stage, &[seen.view(&ride)], STRIP, &now)
            .expect("a picture")
            .remove(0)
    };
    let mut last = picture(0.0);
    let mut changes = (0..=count + AFTER).map(|_| {
        let now = picture(pace);
        apart(&std::mem::replace(&mut last, now), &last)
    });
    let usual = changes.by_ref().take(count).fold(0.0, f32::max);
    let jump = changes.next().expect("the step across");
    (jump, changes.fold(usual, f32::max))
}

/// Where the picture across is taken from.
#[derive(Clone, Copy)]
enum Seen {
    Seat,
    /// From over the sea back at the cliff: from the seat the grass hides it.
    Cliff,
}

impl Seen {
    fn view(self, ride: &Ride) -> View {
        let aspect = STRIP[0] as f32 / STRIP[1] as f32;
        match self {
            Seen::Seat => ride.view(aspect),
            Seen::Cliff => View {
                at: vec3(0.0, -14.0, -75.0),
                turned: Quat::from_rotation_y(std::f32::consts::PI),
                lens: Lens::even(1.0, aspect),
            },
        }
    }
}

/// Place and time are told to the shader within bounds: where they start anew, nothing of
/// the picture does.
#[test]
fn nothing_jumps_where_place_and_time_start_anew() {
    let Some(gpu) = gpu() else { return };
    let place: fn(&Setting) -> f32 = |s| s.own[0].y;
    let time: fn(&Setting) -> f32 = |s| s.own[0].w;
    // One round of the land within the way.
    let land: fn(&Setting) -> f32 = |s| s.own[0].x;
    let mut jumps = Vec::new();
    for kind in Kind::ALL {
        for (name, motion, number) in [
            ("place", Motion::Full, place),
            ("time", Motion::Reduced, time),
            ("land", Motion::Full, land),
        ] {
            let (jump, usual) = across(&gpu, kind, motion, number, Seen::Seat);
            if jump > usual * 1.5 + UNSEEN {
                jumps.push(format!("{kind:?}, {name}: {jump:.3}, else {usual:.3}"));
            }
        }
    }
    let (jump, usual) = across(&gpu, Kind::Coast, Motion::Full, land, Seen::Cliff);
    if jump > usual * 1.5 + UNSEEN {
        jumps.push(format!("the cliff: {jump:.3}, else {usual:.3}"));
    }
    assert!(jumps.is_empty(), "the picture jumps: {jumps:#?}");
}
