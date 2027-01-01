//! A land that wanders with the eye (`Land::roaming`), on the card.
// A test that says what it measured.
#![allow(clippy::print_stdout)]

mod common;
#[path = "land/field.rs"]
mod field;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use common::gpu;
use field::{Field, plant, thing};
use klang_buehne::glam::{Quat, Vec2, Vec3, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::{Form, Land, Plant};
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
const SIGHT: f32 = 2000.0;
/// A sky no ground has.
const MAGENTA: Vec3 = vec3(30.0, 0.0, 30.0);
/// Metres a frame at 30 m/s and 60 frames.
const STRIDE: f32 = 0.5;

fn hills(at: Vec2) -> f32 {
    12.0 * (at.x * 0.021).sin() * (at.y * 0.017).cos()
        + 2.0 * (at.x * 0.11 + at.y * 0.083).sin()
        + 40.0 * (at.x * 0.0031 + 1.0).sin() * (at.y * 0.0023).sin()
}

fn plants() -> Vec<Plant> {
    let mut trees = plant(Form::Conifer, 7.0, 9.0);
    trees.reach = 400.0;
    let mut grass = plant(Form::Grass, 0.6, 0.6);
    grass.reach = 30.0;
    vec![grass, trees]
}

fn wandering(plants: Vec<Plant>) -> Land {
    Land::roaming(1.0, SIGHT, hills, plants)
}

fn field(land: Land) -> Field {
    let mut field = Field::new(land);
    field.sun = (vec3(0.5, 0.5, 0.3).normalize(), 2.5);
    field.sky = MAGENTA;
    field
}

/// From `above` metres over the ground at `at`, looking on towards -z and down by `tip`.
fn eye(at: Vec2, above: f32, tip: f32) -> View {
    View {
        at: vec3(at.x, hills(at) + above, at.y),
        turned: Quat::from_rotation_x(-tip),
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

struct Look {
    gpu: Gpu,
    stage: Stage,
    field: Field,
}

impl Look {
    fn new(field: Field) -> Option<Self> {
        let gpu = gpu()?;
        let stage = Stage::new(&gpu, &field, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        Some(Self { gpu, stage, field })
    }

    /// One frame, whatever of the land has come.
    fn draw(&mut self, view: View) -> Vec<u8> {
        let sound = Ear::default().sound;
        let mut setting = self.field.step(0.0, &sound);
        // Shadows around what is looked at.
        setting.sun.about = vec3(view.at.x, view.at.y - 5.0, view.at.z - 20.0);
        let now = Now {
            props: self.field.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        still(&self.gpu, &mut self.stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0)
    }

    /// The picture once all in sight has come.
    fn settled(&mut self, view: View) -> Vec<u8> {
        for _ in 0..4000 {
            let picture = self.draw(view);
            if self.field.land.as_ref().expect("land").complete() {
                return picture;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        panic!("the land never came");
    }
}

/// Pixels of the sky.
fn sky(picture: &[u8]) -> usize {
    let all = picture.as_chunks::<4>().0.iter();
    all.filter(|p| p[0] > 120 && p[2] > 120 && p[1] < 80)
        .count()
}

/// Mean difference of two pictures, per value.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

#[test]
fn the_ground_is_drawn_where_rust_says_it_is() {
    for at in [vec2(3.3, -2.6), vec2(-1511.7, 808.2)] {
        let high = wandering(Vec::new()).height(at);
        assert!((high - hills(at)).abs() < 0.1, "{high} {}", hills(at));
        for (off, shows) in [(0.08, true), (-0.08, false)] {
            let plate = thing(
                vec3(0.03, 0.01, 0.03),
                vec3(at.x, high + off, at.y),
                Vec3::Y,
            )
            .glow(8.0);
            let mut field = Field::new(wandering(Vec::new())).things(vec![plate]);
            field.ambient = 0.2;
            let Some(mut look) = Look::new(field) else {
                return;
            };
            let view = View {
                at: vec3(at.x, high + 2.0, at.y),
                turned: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                lens: Lens::even(0.06, SIZE[0] as f32 / SIZE[1] as f32),
            };
            let picture = look.settled(view);
            let green = picture
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| i32::from(p[1]) > i32::from(p[0]) + 60);
            assert_eq!(green, shows, "at {at}, {off} m from the ground at {high}");
        }
    }
}

#[test]
fn after_a_long_drive_it_looks_as_if_set_down_there() {
    let Some(mut driven) = Look::new(field(wandering(plants()))) else {
        return;
    };
    let mut at = vec2(0.0, 0.0);
    driven.settled(eye(at, 6.0, 0.2));
    // 2.4 km ahead, then aslant and back: strips come in from every side.
    for (way, legs) in [
        (vec2(0.0, -1.0), 60),
        (vec2(0.8, -0.6), 30),
        (vec2(-1.0, 0.3), 30),
    ] {
        for _ in 0..legs {
            at += way * 20.0;
            driven.draw(eye(at, 6.0, 0.2));
        }
    }
    let after = driven.settled(eye(at, 6.0, 0.2));
    let mut fresh = Look::new(field(wandering(plants()))).expect("a card");
    let wanted = fresh.settled(eye(at, 6.0, 0.2));
    let by = apart(&after, &wanted);
    println!("after the drive: {by} apart");
    assert!(after == wanted, "{by}");
}

#[test]
fn a_drive_does_not_pop() {
    let Some(mut look) = Look::new(field(wandering(plants()))) else {
        return;
    };
    let start = vec2(0.0, 0.0);
    // Level with the start all the way: only the land goes by.
    let view = |i: usize| {
        let mut view = eye(start, 45.0, 0.3);
        view.at.z -= i as f32 * STRIDE;
        view
    };
    let mut last = look.settled(view(0));
    let mut changes = Vec::new();
    // 300 m: every chunk border of the fine levels, and several of the coarse.
    for i in 1..600 {
        let picture = look.draw(view(i));
        changes.push(apart(&last, &picture));
        // Now and then: what was shown on the way is what has all come.
        if i % 150 == 0 {
            let whole = look.settled(view(i));
            let late = apart(&picture, &whole);
            assert!(late < 0.3, "frame {i} lags by {late}");
            last = whole;
            continue;
        }
        last = picture;
    }
    let mut sorted = changes.clone();
    sorted.sort_by(f32::total_cmp);
    let (mid, most) = (sorted[sorted.len() / 2], sorted[sorted.len() - 1]);
    println!("a frame changes by {mid}, at most {most}");
    assert!(most < mid * 2.0 + 0.5, "{most} against {mid}");
}

#[test]
fn a_jump_shows_no_hole_and_then_all() {
    let Some(mut look) = Look::new(field(wandering(plants()))) else {
        return;
    };
    look.settled(eye(Vec2::ZERO, 30.0, 0.9));
    // Within the coarsest level's window: it stands in until the finer ones have come.
    let there = vec2(900.0, -700.0);
    let first = look.draw(eye(there, 30.0, 0.9));
    assert_eq!(sky(&first), 0, "sky through the ground");
    let then = look.settled(eye(there, 30.0, 0.9));
    assert_eq!(sky(&then), 0);
}

#[test]
fn what_has_changed_is_drawn_anew() {
    let lift = Arc::new(AtomicU32::new(0));
    let build = |lift: Arc<AtomicU32>| {
        Land::roaming(
            1.0,
            SIGHT,
            move |at| {
                let up = lift.load(Ordering::Relaxed) as f32;
                hills(at) + if at.y < -20.0 { up } else { 0.0 }
            },
            plants(),
        )
    };
    let land = build(lift.clone());
    let Some(mut look) = Look::new(field(land.clone())) else {
        return;
    };
    let view = eye(Vec2::ZERO, 25.0, 0.35);
    let before = look.settled(view);
    lift.store(12, Ordering::Relaxed);
    land.changed(vec2(-1e5, -1e5), vec2(1e5, -20.0));
    assert!((land.height(vec2(0.0, -100.0)) - hills(vec2(0.0, -100.0))).abs() < 0.5);
    look.draw(view);
    let after = look.settled(view);
    let mut fresh = Look::new(field(build(lift.clone()))).expect("a card");
    let wanted = fresh.settled(view);
    assert!(apart(&before, &after) > 1.0, "it did not change");
    assert!(after == wanted, "{}", apart(&after, &wanted));
}
