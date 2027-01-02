//! Land and what grows on it (`Scene::land`).
// A test that says what it measured.
#![allow(clippy::print_stdout)]

mod common;
#[path = "land/field.rs"]
mod field;
#[path = "../examples/land/scenes.rs"]
mod scenes;

use common::{FRAME, MOST, gpu, luminance, pound, worst_swing};
use field::{Field, plant, thing};
use klang_buehne::glam::{Quat, Vec2, Vec3, vec2, vec3, vec4};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Water};
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Change, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];
/// A sky no ground has.
const MAGENTA: Vec3 = vec3(30.0, 0.0, 30.0);
const TIERS: [Quality; 4] = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];

// ---- lands ----------------------------------------------------------------------------------

fn level(_: Vec2) -> f32 {
    0.0
}

fn hills(at: Vec2) -> f32 {
    4.0 * (at.x * 0.11).sin() * (at.y * 0.07).cos() + 1.5 * (at.x * 0.31 + at.y * 0.23).sin()
}

fn bare(height: fn(Vec2) -> f32) -> Land {
    Land::new(256.0, 1.0, height, Vec::new())
}

fn grown(height: fn(Vec2) -> f32, plants: Vec<Plant>) -> Land {
    Land::new(64.0, 1.0, height, plants)
}

/// A clump of four at the middle: one in each square of 0.8 m around it.
fn middle(spot: Spot) -> f32 {
    f32::from(spot.at.x.abs() < 0.8 && spot.at.z.abs() < 0.8)
}

fn left(spot: Spot) -> f32 {
    f32::from(spot.at.x < 0.0)
}

fn one(form: Form, tall: f32) -> Plant {
    Plant {
        grows: middle,
        ..plant(form, 0.8, tall)
    }
}

// ---- looking --------------------------------------------------------------------------------

fn head(at: Vec3, turn: f32, tip: f32, height: f32) -> View {
    View {
        at,
        turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(tip),
        lens: Lens::even(height, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// Straight down from `high` over `(x, z)`.
fn above(x: f32, z: f32, high: f32) -> View {
    head(vec3(x, high, z), 0.0, -std::f32::consts::FRAC_PI_2, 0.8)
}

struct Look {
    gpu: Gpu,
    stage: Stage,
}

impl Look {
    fn new(scene: &Field, quality: Quality) -> Option<Self> {
        let gpu = gpu()?;
        let stage = Stage::new(&gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
        Some(Self { gpu, stage })
    }

    fn shoot(&mut self, scene: &mut Field, views: &[View]) -> Vec<Vec<u8>> {
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = Now {
            props: scene.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        still(&self.gpu, &mut self.stage, views, SIZE, &now).expect("a picture")
    }

    fn seen(&mut self, scene: &mut Field, view: View) -> Vec<u8> {
        self.shoot(scene, &[view]).remove(0)
    }
}

fn pixel(view: &View, at: Vec3) -> [u32; 2] {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as u32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as u32;
    assert!(x < SIZE[0] && y < SIZE[1], "{at} is out of sight");
    [x, y]
}

fn rgb(picture: &[u8], [x, y]: [u32; 2]) -> [i32; 3] {
    let i = (y * SIZE[0] + x) as usize * 4;
    [0, 1, 2].map(|c| i32::from(picture[i + c]))
}

/// Pixels that are far more green than red and blue.
fn greens(picture: &[u8]) -> Vec<[u32; 2]> {
    let all = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| [x, y]));
    all.filter(|&at| {
        let [r, g, b] = rgb(picture, at);
        g > r + 60 && g > b + 60
    })
    .collect()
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

/// A field whose plants shine green on black ground under a black sky.
fn glowing(land: Land) -> Field {
    let mut field = Field::new(land);
    field.green = vec3(0.0, 4.0, 0.0);
    field.sky = Vec3::ZERO;
    field.ambient = 0.0;
    field
}

// ---- tests ----------------------------------------------------------------------------------

#[test]
fn the_ground_is_drawn_where_rust_says_it_is() {
    let land = bare(hills);
    let places = [
        vec2(3.3, -2.6),
        vec2(-11.7, 8.2),
        vec2(20.4, 15.9),
        vec2(0.0, 0.0),
    ];
    for at in places {
        let high = land.height(at);
        // A plate just above the ground shows, one just under it does not.
        for (off, shows) in [(0.08, true), (-0.08, false)] {
            let plate = thing(
                vec3(0.03, 0.01, 0.03),
                vec3(at.x, high + off, at.y),
                Vec3::Y,
            )
            // Not brighter: a very bright green runs out to white (AgX).
            .glow(1.0);
            let mut field = Field::new(land.clone()).things(vec![plate]);
            field.ambient = 0.2;
            let Some(mut look) = Look::new(&field, Quality::HIGH) else {
                return;
            };
            let view = head(
                vec3(at.x, high + 2.0, at.y),
                0.0,
                -std::f32::consts::FRAC_PI_2,
                0.06,
            );
            let picture = look.seen(&mut field, view);
            let seen = !greens(&picture).is_empty();
            assert_eq!(seen, shows, "at {at}, {off} m from the ground at {high}");
        }
    }
}

#[test]
fn no_sky_shows_through_the_ground() {
    let mut field = Field::new(bare(hills));
    field.sky = MAGENTA;
    for quality in [Quality::HIGH, Quality::PLAIN] {
        let Some(mut look) = Look::new(&field, quality) else {
            return;
        };
        for i in 0..24 {
            let n = i as f32;
            let at = vec3(-60.0 + 5.3 * n, 8.0 + 3.0 * (i % 7) as f32, 40.0 - 4.1 * n);
            let view = head(at, n * 0.71, -0.75 - 0.02 * (i % 5) as f32, 0.9);
            let picture = look.seen(&mut field, view);
            let holes = picture
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] > 120 && p[2] > 120 && p[1] < 80)
                .count();
            assert_eq!(holes, 0, "from {at}, look {i}");
        }
    }
}

#[test]
fn plants_stand_on_the_ground() {
    for (high, form) in [(7.3, Form::Bush), (-5.1, Form::Conifer), (2.0, Form::Grass)] {
        // Level, seen from its own height: every foot lies on the horizon.
        let land = Land::new(64.0, 1.0, move |_| high, vec![one(form, 2.0)]);
        let mut field = glowing(land);
        let Some(mut look) = Look::new(&field, Quality::HIGH) else {
            return;
        };
        // From a metre up: what would reach into the ground is hidden by it.
        let view = head(vec3(0.0, high + 1.0, 14.0), 0.0, -0.07, 0.3);
        let picture = look.seen(&mut field, view);
        let lowest = greens(&picture)
            .iter()
            .map(|p| p[1])
            .max()
            .expect("a plant");
        let foot = pixel(&view, vec3(0.0, high, 0.7))[1];
        assert!(
            lowest.abs_diff(foot) <= 4,
            "{form:?}: lowest {lowest}, foot {foot}"
        );
    }
}

#[test]
fn they_grow_as_the_rule_says() {
    fn half(spot: Spot) -> f32 {
        if spot.at.x < 0.0 { 0.25 } else { 1.0 }
    }
    let count = |grows: fn(Spot) -> f32| {
        let kind = Plant {
            grows,
            ..plant(Form::Bush, 1.6, 0.6)
        };
        let mut field = glowing(grown(level, vec![kind]));
        let mut look = Look::new(&field, Quality::HIGH)?;
        let picture = look.seen(&mut field, above(0.0, 0.0, 30.0));
        let all = greens(&picture);
        let at_left = all.iter().filter(|p| p[0] < SIZE[0] / 2 - 4).count();
        let at_right = all.iter().filter(|p| p[0] > SIZE[0] / 2 + 4).count();
        Some((at_left, at_right))
    };
    let Some((l, r)) = count(left) else { return };
    assert!(l > 300 && r == 0, "{l} left, {r} right");
    let (thin, thick) = count(half).expect("a card");
    let share = thin as f32 / thick as f32;
    assert!((0.12..0.55).contains(&share), "{thin} of {thick}");
}

#[test]
fn the_same_input_gives_the_same_picture() {
    let land = grown(
        hills,
        vec![
            plant(Form::Grass, 0.5, 0.5),
            plant(Form::Broadleaf, 6.0, 5.0),
        ],
    );
    let view = head(vec3(0.0, 9.0, 20.0), 0.2, -0.3, 0.9);
    let shot = || {
        let mut field = Field::new(land.clone());
        field.sun = (vec3(0.4, 0.6, 0.3).normalize(), 2.0);
        let mut look = Look::new(&field, Quality::HIGH)?;
        Some(look.seen(&mut field, view))
    };
    let Some(first) = shot() else { return };
    assert!(first == shot().expect("a card"));
}

#[test]
fn the_steps_of_distance_do_not_pop() {
    let trees = Plant {
        grows: middle,
        ..plant(Form::Broadleaf, 0.8, 4.0)
    };
    let mut field = glowing(grown(level, vec![trees]));
    // Not brighter: a very bright green runs out to white (AgX), and edges count unevenly.
    field.green = vec3(0.0, 1.0, 0.0);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    // Back from 12 m to 90 m, through both changes of mesh; the tree is kept one size in the
    // picture by a narrowing lens.
    let mut shares = Vec::new();
    for i in 0..160 {
        let far = 12.0 * (90.0f32 / 12.0).powf(i as f32 / 159.0);
        let view = head(vec3(0.0, 2.0, far), 0.0, 0.0, 2.0 * (3.0 / far).atan());
        let picture = look.seen(&mut field, view);
        shares.push(greens(&picture).len() as f32);
    }
    let steps: Vec<f32> = shares.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let most = steps.iter().copied().fold(0.0, f32::max);
    let whole = shares.iter().copied().fold(0.0, f32::max);
    println!("tree: {whole} pixels at most, largest step {most}");
    assert!(whole > 500.0 && most < whole * 0.06, "{most} of {whole}");
}

#[test]
fn wind_moves_them_and_stands_with_its_clock() {
    let mut field = Field::new(grown(level, vec![plant(Form::Grass, 0.4, 0.8)]));
    field.sun = (vec3(0.4, 0.6, 0.3).normalize(), 2.0);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let view = head(vec3(0.0, 2.0, 6.0), 0.0, -0.35, 0.8);
    field.wind = vec4(3.0, 1.0, 0.8, 0.5);
    let first = look.seen(&mut field, view);
    let still_ = look.seen(&mut field, view);
    assert!(first == still_, "a pause stands still");
    field.wind = vec4(9.0, 3.0, 0.8, 0.5);
    let moved = look.seen(&mut field, view);
    let by = apart(&first, &moved);
    assert!(by > 2.0, "{by}");
}

/// A wood 300 m off.
fn far_wood(spot: Spot) -> f32 {
    f32::from((-340.0..-260.0).contains(&spot.at.z) && spot.at.x.abs() < 80.0)
}

/// Wind that moves a tree by less than a pixel only makes it twinkle.
#[test]
fn a_far_wood_stands_still_in_the_wind() {
    let firs = Plant {
        reach: 600.0,
        grows: far_wood,
        ..plant(Form::Conifer, 5.0, 11.0)
    };
    let mut field = Field::new(Land::new(512.0, 1.0, level, vec![firs]));
    field.sun = (vec3(0.4, 0.6, 0.3).normalize(), 2.0);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let view = head(vec3(0.0, 14.0, 0.0), 0.0, -0.03, 0.3);

    let mut swaying = |clock: f32| {
        field.wind = vec4(3.0, clock, 1.0, 1.0);
        look.seen(&mut field, view)
    };
    let first = swaying(0.0);
    let changed = (1..8).map(|i| {
        let next = swaying(i as f32 * 0.13);
        let pixels = first.chunks(4).zip(next.chunks(4));
        pixels
            .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 6))
            .count()
    });
    let most = changed.max().unwrap_or(0);
    assert!(apart(&first, &swaying(0.0)) == 0.0, "a pause stands still");
    assert!(most == 0, "{most} pixels twinkle");
}

#[test]
fn a_tree_throws_a_shadow() {
    let tree = one(Form::Broadleaf, 6.0);
    let mut field = Field::new(grown(level, vec![tree]));
    field.sun = (vec3(0.7, 0.7, 0.0).normalize(), 3.0);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let view = above(0.0, 0.0, 24.0);
    let picture = look.seen(&mut field, view);
    // The sun comes from +x: the crown's shadow lies towards -x.
    let dark = rgb(&picture, pixel(&view, vec3(-4.5, 0.0, 0.0)))[0];
    let lit = rgb(&picture, pixel(&view, vec3(7.0, 0.0, 0.0)))[0];
    assert!(dark + 25 < lit, "{dark} in the shadow, {lit} beside it");
}

#[test]
fn light_comes_through_leaves() {
    let fern = one(Form::Leaves, 2.0);
    let shot = |sun: Vec3| {
        let mut field = Field::new(grown(level, vec![fern]));
        field.sun = (sun, 3.0);
        field.ambient = 0.05;
        field.sky = Vec3::ZERO;
        let mut look = Look::new(&field, Quality::HIGH)?;
        let view = head(vec3(0.0, 1.6, 4.0), 0.0, -0.15, 0.8);
        let picture = look.seen(&mut field, view);
        // Leaves only: the ground is brown, they are green.
        let leaves = greens_dim(&picture);
        let sum: i32 = leaves.iter().map(|&p| rgb(&picture, p)[1]).sum();
        Some(sum as f32 / leaves.len().max(1) as f32)
    };
    // The sun behind the leaves, high enough to light none of the faces seen.
    let Some(through) = shot(vec3(0.0, 0.5, -1.0).normalize()) else {
        return;
    };
    let dark = shot(vec3(0.0, -1.0, 0.0)).expect("a card");
    println!("leaves: {through} against the light, {dark} without sun");
    assert!(through > dark * 1.8 + 10.0, "{through} vs {dark}");
}

/// Pixels more green than red.
fn greens_dim(picture: &[u8]) -> Vec<[u32; 2]> {
    let all = (0..SIZE[1]).flat_map(|y| (0..SIZE[0]).map(move |x| [x, y]));
    all.filter(|&at| {
        let [r, g, b] = rgb(picture, at);
        g > r + 8 && g > b + 8
    })
    .collect()
}

#[test]
fn every_tier_draws_ground_and_plants() {
    let mut field = glowing(grown(level, vec![plant(Form::Grass, 0.4, 0.6)]));
    field.soil = vec3(0.3, 0.0, 0.0);
    for quality in TIERS {
        let Some(mut look) = Look::new(&field, quality) else {
            return;
        };
        let view = head(vec3(0.0, 3.0, 6.0), 0.0, -0.6, 0.8);
        let picture = look.seen(&mut field, view);
        let grass = greens(&picture).len();
        let soil = picture
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 60 && p[1] < 40)
            .count();
        assert!(
            grass > 100 && soil > 100,
            "{quality:?}: {grass} grass, {soil} soil"
        );
    }
}

#[test]
fn what_has_no_plants_pays_for_none() {
    let triangles = |plants: Vec<Plant>| {
        let mut field = Field::new(grown(level, plants));
        let mut look = Look::new(&field, Quality::HIGH)?;
        look.seen(&mut field, head(vec3(0.0, 3.0, 6.0), 0.0, -0.4, 0.8));
        Some(look.stage.spent(&look.gpu).tally)
    };
    let Some(none) = triangles(Vec::new()) else {
        return;
    };
    let some = triangles(vec![plant(Form::Grass, 0.4, 0.6)]).expect("a card");
    assert!(
        some.triangles > none.triangles + 10_000,
        "{some:?} {none:?}"
    );

    // And a scene without land draws its sky and its sheets, nothing else.
    let mut field = Field::new(bare(level));
    field.land = None;
    let mut look = Look::new(&field, Quality::HIGH).expect("a card");
    look.seen(&mut field, head(vec3(0.0, 3.0, 6.0), 0.0, -0.4, 0.8));
    let tally = look.stage.spent(&look.gpu).tally;
    // One triangle over the whole picture for each step: no mesh.
    assert!(tally.triangles == tally.draws, "{tally:?}");
}

#[test]
fn two_eyes_see_the_plants_from_two_places() {
    let mut field = glowing(grown(level, vec![plant(Form::Bush, 1.5, 0.8)]));
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let pair = head(vec3(0.0, 2.0, 6.0), 0.0, -0.3, 0.8).pair(0.3);
    let pictures = look.shoot(&mut field, &pair);
    let seen = pictures.iter().map(|p| greens(p).len()).collect::<Vec<_>>();
    assert!(seen[0] > 200 && seen[1] > 200, "{seen:?}");
    assert!(pictures[0] != pictures[1]);
}

#[test]
fn water_mirrors_the_trees_and_the_ground() {
    let tree = one(Form::Conifer, 6.0);
    let mut field = glowing(grown(|at| if at.y > 3.0 { -1.0 } else { 0.0 }, vec![tree]));
    field.waters = vec![Water {
        at: vec3(0.0, -0.3, 23.0),
        half: vec2(30.0, 20.0),
    }];
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let view = head(vec3(0.0, 2.0, 16.0), 0.0, -0.1, 0.9);
    let picture = look.seen(&mut field, view);
    let below = pixel(&view, vec3(0.0, -0.3 - 2.5, 0.0))[1];
    let near = greens(&picture)
        .iter()
        .filter(|p| p[1] >= below - 6)
        .count();
    assert!(near > 10, "{near} mirrored pixels");
}

#[test]
fn a_change_of_scenes_ends_with_the_land() {
    let mut dry = Field::new(bare(level));
    dry.land = None;
    let mut wet = glowing(grown(level, vec![plant(Form::Bush, 1.5, 0.8)]));
    let view = head(vec3(0.0, 2.0, 6.0), 0.0, -0.3, 0.8);
    let Some(mut fresh) = Look::new(&wet, Quality::HIGH) else {
        return;
    };
    let wanted = fresh.seen(&mut wet, view);

    let mut run = Look::new(&dry, Quality::HIGH).expect("a card");
    run.seen(&mut dry, view);
    let loaded = run.stage.loader(&run.gpu).load(&wet).expect("loads");
    let how = Change {
        way: Way::Fade,
        seconds: 0.1,
    };
    run.stage.change(&run.gpu, loaded, how);
    let sound = Ear::default().sound;
    let mut last = Vec::new();
    for i in 0..12 {
        let (new, old) = (wet.step(FRAME, &sound), dry.step(FRAME, &sound));
        let time = i as f32 * FRAME;
        let now = Now {
            props: wet.props(),
            setting: &new,
            sound: &sound,
            time,
        };
        let before = Now {
            props: dry.props(),
            setting: &old,
            sound: &sound,
            time,
        };
        last = still_changing(&run.gpu, &mut run.stage, &[view], SIZE, &now, &before)
            .expect("a picture")
            .remove(0);
    }
    assert!(apart(&last, &wanted) < 1.0);
}

#[test]
fn a_change_of_tier_keeps_the_field() {
    let mut field = glowing(grown(level, vec![plant(Form::Grass, 0.4, 0.6)]));
    let view = head(vec3(0.0, 3.0, 6.0), 0.0, -0.6, 0.8);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let first = look.seen(&mut field, view);
    look.stage.refine(&look.gpu, Quality::PLAIN);
    assert!(greens(&look.seen(&mut field, view)).len() > 100);
    look.stage.refine(&look.gpu, Quality::HIGH);
    assert!(look.seen(&mut field, view) == first);
}

#[test]
fn thin_blades_do_not_flicker() {
    let mut field = Field::new(grown(level, vec![plant(Form::Grass, 0.35, 0.5)]));
    field.sun = (vec3(0.4, 0.6, 0.3).normalize(), 2.5);
    for quality in [Quality::HIGH, Quality::LOW] {
        let Some(mut look) = Look::new(&field, quality) else {
            return;
        };
        // A quarter of a pixel further round with every picture.
        let step = 0.8 / SIZE[1] as f32 / 4.0;
        let mut last = Vec::new();
        let mut most = 0.0f32;
        for i in 0..24 {
            let view = head(vec3(0.0, 2.0, 8.0), step * i as f32, -0.25, 0.8);
            let picture = look.seen(&mut field, view);
            if !last.is_empty() {
                most = most.max(apart(&last, &picture));
            }
            last = picture;
        }
        let view = head(vec3(0.0, 2.0, 8.0), step * 27.0, -0.25, 0.8);
        let whole = apart(&last, &look.seen(&mut field, view));
        println!(
            "{} samples: {most} a quarter pixel, {whole} a whole",
            quality.samples
        );
        // A quarter of the step changes well under all that a whole one does, and little.
        assert!(most < whole * 0.65 && most < 7.5, "{most} of {whole}");
    }
}

#[test]
fn music_does_not_make_it_flash() {
    let land = grown(
        hills,
        vec![
            plant(Form::Grass, 0.5, 0.6),
            plant(Form::Broadleaf, 7.0, 5.0),
        ],
    );
    let mut field = Field::new(land);
    field.sun = (vec3(0.4, 0.6, 0.3).normalize(), 2.5);
    let Some(mut look) = Look::new(&field, Quality::HIGH) else {
        return;
    };
    let view = head(vec3(0.0, 8.0, 18.0), 0.0, -0.35, 0.9);
    let mut ear = Ear::default();
    let mut travel = 0.0;
    let lights: Vec<f32> = (0..90)
        .map(|frame| {
            pound(&mut ear, frame as f32 * FRAME);
            let sound = &ear.sound;
            travel += FRAME * (2.0 + 8.0 * sound.low);
            field.wind = vec4(travel, frame as f32 * FRAME, sound.low, sound.high);
            luminance(&look.seen(&mut field, view))
        })
        .collect();
    let worst = worst_swing(&lights);
    println!("land: {worst}");
    assert!(worst < MOST * 0.85, "{worst}");
}

#[test]
fn the_four_lands_do_not_flash() {
    // The alps' four million heights take minutes to work out in a test build; their
    // beat moves less than the others' (0.0025 of the 0.017).
    for kind in scenes::Kind::ALL
        .into_iter()
        .filter(|&k| k != scenes::Kind::Alps)
    {
        let mut scene = scenes::Small::new(kind);
        let Some(gpu) = gpu() else { return };
        let view = kind.view(scene.land().expect("land"), 16.0 / 9.0);
        let mut stage =
            Stage::new(&gpu, &scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let lights: Vec<f32> = (0..60)
            .map(|frame| {
                let time = frame as f32 * FRAME;
                pound(&mut ear, time);
                let setting = scene.step(FRAME, &ear.sound);
                let now = Now {
                    props: scene.props(),
                    setting: &setting,
                    sound: &ear.sound,
                    time,
                };
                let shot = still(&gpu, &mut stage, &[view], [160, 90], &now);
                luminance(&shot.expect("a picture")[0])
            })
            .collect();
        let worst = worst_swing(&lights);
        println!("{kind:?}: {worst}");
        assert!(worst < MOST * 0.85, "{kind:?}: {worst}");
    }
}
