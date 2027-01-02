//! Sheets of water (`shaders/water.wgsl`): they mirror, bend, swallow and dapple.
// A test that says what it measured.
#![allow(clippy::print_stdout)]

mod common;
#[path = "water/haze.rs"]
mod haze;
#[path = "water/pond.rs"]
mod pond;
use pond::{Pond, ROUGH, STILL, Stuffed, floor, sheet, thing};
#[path = "../examples/water/scenes.rs"]
mod scenes;

use std::sync::Arc;

use common::{FRAME, MOST, gpu, gpu_metered, luminance, pound, worst_swing};
use klang_buehne::glam::{Quat, Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::mesh;
use klang_buehne::model::Model;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, Cloud, Scene, Setting, Swarm, Water};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};
use scenes::{Kind, Small};

const SIZE: [u32; 2] = [160, 120];

// ---- looking ------------------------------------------------------------------------------

/// From `at`, tipped by `pitch` radians (down below 0).
fn head(at: Vec3, pitch: f32) -> View {
    View {
        at,
        turned: Quat::from_rotation_x(pitch),
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn now<'a>(scene: &'a Pond, setting: &'a Setting, sound: &'a Sound) -> Now<'a> {
    Now {
        props: scene.props(),
        setting,
        sound,
        time: 0.0,
    }
}

fn shoot(gpu: &Gpu, scene: &mut Pond, quality: Quality, views: &[View]) -> Vec<Vec<u8>> {
    let mut stage = Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = now(scene, &setting, &sound);
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture")
}

fn seen(gpu: &Gpu, scene: &mut Pond, view: View) -> Vec<u8> {
    shoot(gpu, scene, Quality::HIGH, &[view]).remove(0)
}

fn pixel(view: &View, at: Vec3) -> [u32; 2] {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as u32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as u32;
    assert!(x < SIZE[0] && y < SIZE[1], "{at} is out of sight");
    [x, y]
}

/// Mean green of 3 by 3 pixels where `at` of the scene is seen.
fn level_at(picture: &[u8], view: &View, at: Vec3) -> f32 {
    let [x, y] = pixel(view, at);
    let mut sum = 0.0;
    for (dx, dy) in (0..3).flat_map(|x| (0..3).map(move |y| (x, y))) {
        let i = ((y + dy - 1) * SIZE[0] + x + dx - 1) as usize * 4;
        sum += f32::from(picture[i + 1]);
    }
    sum / 9.0
}

fn mirrored(at: Vec3) -> Vec3 {
    at * vec3(1.0, -1.0, 1.0)
}

/// Mean and 99th percentile of the difference of the green values.
fn apart(a: &[u8], b: &[u8]) -> (f32, u8) {
    let mut all: Vec<u8> = a
        .iter()
        .zip(b)
        .skip(1)
        .step_by(4)
        .map(|(a, b)| a.abs_diff(*b))
        .collect();
    all.sort_unstable();
    let mean = all.iter().map(|&v| f32::from(v)).sum::<f32>() / all.len() as f32;
    (mean, all[all.len() * 99 / 100])
}

/// A look over the water from a metre above it.
fn over() -> View {
    head(vec3(0.0, 1.0, 0.0), -0.27)
}

/// A bright block above a dim one.
fn tower() -> Vec<Thing> {
    let part =
        |y: f32, glow: f32| thing(Vec3::splat(0.5), vec3(0.0, y, -6.0), Vec3::ONE).glow(glow);
    vec![part(1.7, 12.0), part(1.1, 2.0)]
}

const TOP: Vec3 = vec3(0.0, 1.7, -5.75);
const LOWER: Vec3 = vec3(0.0, 1.1, -5.75);

// ---- tests --------------------------------------------------------------------------------

#[test]
fn a_still_mirror_shows_a_thing_upside_down() {
    let Some(gpu) = gpu() else { return };
    let picture = seen(&gpu, &mut Pond::new(tower(), STILL), over());
    let top = level_at(&picture, &over(), mirrored(TOP));
    let low = level_at(&picture, &over(), mirrored(LOWER));
    let beside = level_at(&picture, &over(), mirrored(TOP) + Vec3::X * 1.5);
    assert!(pixel(&over(), mirrored(TOP))[1] > pixel(&over(), mirrored(LOWER))[1]);
    assert!(
        top > low + 30.0 && low > beside + 15.0,
        "{top} {low} {beside}"
    );
}

#[test]
fn what_is_out_of_sight_is_mirrored_too() {
    let Some(gpu) = gpu() else { return };
    let high = vec3(0.0, 3.8, -6.0);
    let lamp = thing(Vec3::splat(0.8), high, Vec3::ONE).glow(60.0);
    let view = head(vec3(0.0, 1.0, 0.0), -0.32);
    let direct = view.matrix().project_point3(high);
    assert!(direct.y > 1.2, "the lamp is in sight: {direct}");
    let picture = seen(&gpu, &mut Pond::new(vec![lamp], STILL), view);
    let there = level_at(&picture, &view, mirrored(high - Vec3::Y * 0.15));
    assert!(there > 80.0, "{there}");
}

#[test]
fn a_flat_look_mirrors_more_than_a_steep_one() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed {
        sky: 0.6,
        absorb: 50.0,
        ..STILL
    };
    let view = head(vec3(0.0, 1.0, 0.0), -0.4);
    let picture = seen(&gpu, &mut Pond::new(Vec::new(), stuff), view);
    let flat = level_at(&picture, &view, vec3(0.0, 0.0, -15.0));
    let steep = level_at(&picture, &view, vec3(0.0, 0.0, -1.6));
    assert!(flat > steep * 2.0 + 10.0, "{flat} flat, {steep} steep");
}

#[test]
fn depth_darkens_after_beer_lambert() {
    let Some(gpu) = gpu() else { return };
    let view = head(vec3(0.0, 2.0, -5.0), -std::f32::consts::FRAC_PI_2);
    for (absorb, deep) in [(0.7, 1.0), (0.7, 2.0), (0.35, 3.0)] {
        let glowing = |glow: f32| vec![floor(-deep, Vec3::ONE).glow(glow)];
        let stuff = Stuffed { absorb, ..STILL };
        let wet = seen(&gpu, &mut Pond::new(glowing(1.0), stuff), view);
        // Straight down the surface mirrors 2 %.
        let left = 0.98 * (-absorb * deep).exp();
        let dry = seen(&gpu, &mut Pond::dry(glowing(left), STILL), view);
        let at = vec3(0.1, -deep, -5.1);
        let (got, wanted) = (level_at(&wet, &view, at), level_at(&dry, &view, at));
        assert!(
            (got - wanted).abs() < 4.0,
            "{absorb} {deep}: {got}, wanted {wanted}"
        );
    }
}

#[test]
fn a_thing_before_it_is_not_in_what_lies_under() {
    let Some(gpu) = gpu() else { return };
    let view = head(vec3(0.0, 2.0, 0.0), -0.4);
    let bar = thing(vec3(0.7, 0.12, 0.1), vec3(0.0, 1.25, -2.0), Vec3::Y).glow(3.0);
    let bed = floor(-1.5, Vec3::splat(0.02));
    // Without a mirrored picture: what is left of the bar in the water lay under it.
    let quality = Quality {
        mirror: 0.0,
        ..Quality::HIGH
    };
    let shot = |things: Vec<Thing>, wet: bool| {
        let mut scene = Pond::new(things, ROUGH);
        if !wet {
            scene.waters.clear();
        }
        shoot(&gpu, &mut scene, quality, &[view]).remove(0)
    };
    let dry = shot(vec![bed, bar], false);
    let bare = shot(vec![bed], false);
    let wet = shot(vec![bed, bar], true);
    let clear = shot(vec![bed], true);
    let wide = SIZE[0] as usize;
    let green = |p: &[u8], i: usize| i32::from(p[i * 4 + 1]) - i32::from(p[i * 4]);
    let on_bar = |i: usize| (green(&dry, i) - green(&bare, i)).abs() > 3;
    let all = wide * SIZE[1] as usize;
    let near = |i: usize| {
        [0, 1, wide, wide + 1, wide - 1]
            .iter()
            .any(|&d| on_bar((i + d).min(all - 1)) || on_bar(i.saturating_sub(d)))
    };
    let bled = (0..all)
        .filter(|&i| !near(i) && green(&wet, i) - green(&clear, i) > 12)
        .count();
    assert!((0..all).filter(|&i| on_bar(i)).count() > 100, "no bar");
    assert!(bled == 0, "{bled} pixels of the bar under water");
}

#[test]
fn the_pattern_falls_only_where_the_light_does() {
    let Some(gpu) = gpu() else { return };
    let view = head(vec3(0.0, 3.0, -4.0), -std::f32::consts::FRAC_PI_2);
    let shot = |web: f32| {
        let roof = thing(vec3(3.0, 0.2, 9.0), vec3(4.5, 5.0, -4.0), Vec3::ONE);
        let stuff = Stuffed {
            web,
            sun: (vec3(1.0, 1.0, 0.0), 3.0),
            ..STILL
        };
        let things = vec![floor(-1.0, Vec3::splat(0.5)), roof];
        seen(&gpu, &mut Pond::new(things, stuff), view)
    };
    let (plain, dappled) = (shot(0.0), shot(1.0));
    // Mean difference over the floor from x to x + 1.5.
    let changed = |from: f32| {
        let mut sum = 0.0;
        for i in 0..100 {
            let at = vec3(
                from + (i % 10) as f32 * 0.15,
                -1.0,
                -4.0 + (i / 10) as f32 * 0.15,
            );
            sum += (level_at(&plain, &view, at) - level_at(&dappled, &view, at)).abs();
        }
        sum / 100.0
    };
    let (shaded, lit) = (changed(-2.2), changed(0.6));
    println!("pattern: {lit} in the light, {shaded} in the shade");
    assert!(lit > 6.0 && shaded < 0.5, "{lit} lit, {shaded} shaded");
}

#[test]
fn no_water_costs_nothing() {
    let Some(gpu) = gpu_metered() else { return };
    let spent = |mut scene: Pond| {
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        stage.meter(&gpu);
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let views = [over()];
        still(
            &gpu,
            &mut stage,
            &views,
            SIZE,
            &now(&scene, &setting, &sound),
        )
        .expect("a picture");
        stage.spent(&gpu)
    };
    let without = spent(Pond::dry(tower(), STILL));
    let with = spent(Pond::new(tower(), STILL));
    let ours = |name: &str| name == "water" || name == "mirror";
    assert!(
        !without.passes.iter().any(|p| ours(p.0)),
        "{:?}",
        without.passes
    );
    let timed = |name: &str| with.passes.iter().any(|p| p.0 == name);
    let both = timed("water") && timed("mirror");
    assert!(with.passes.is_empty() || both, "{:?}", with.passes);
    assert!(with.tally.draws > without.tally.draws);
}

/// A water said to be gone (`Setting::dry`) is as if the scene had none there.
#[test]
fn a_drained_water_is_neither_drawn_nor_mirrored() {
    let Some(gpu) = gpu_metered() else { return };
    // A bed under the level: water over it would dim and dapple it.
    let things = || {
        let mut things = tower();
        things.push(floor(-1.5, Vec3::splat(0.3)));
        things
    };
    let stuff = Stuffed {
        absorb: 0.5,
        web: 1.0,
        sun: (Vec3::Y, 2.0),
        ..ROUGH
    };
    let shot = |mut scene: Pond| {
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        stage.meter(&gpu);
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = now(&scene, &setting, &sound);
        let picture = still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
        (picture.concat(), stage.spent(&gpu))
    };
    let mut drained = Pond::new(things(), stuff);
    drained.drained = 1;
    let (drained, spent) = shot(drained);
    let (dry, _) = shot(Pond::dry(things(), stuff));
    let (wet, _) = shot(Pond::new(things(), stuff));
    let ours = |p: &(&str, f32)| p.0 == "water" || p.0 == "mirror";
    assert!(!spent.passes.iter().any(ours), "{:?}", spent.passes);
    let (same, other) = (apart(&drained, &dry), apart(&wet, &dry));
    assert!(same.1 <= 1, "not as without water: {same:?}");
    assert!(other.0 > 1.0, "the water shows nothing: {other:?}");
}

/// Of two waters one can go and the other stay, with its mirrored picture.
#[test]
fn one_water_goes_and_the_other_stays() {
    let Some(gpu) = gpu() else { return };
    let low = Water {
        at: vec3(0.0, -0.5, -20.0),
        ..sheet()
    };
    let shot = |waters: Vec<Water>, drained: u32| {
        let mut scene = Pond::new(tower(), STILL);
        (scene.waters, scene.drained) = (waters, drained);
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = now(&scene, &setting, &sound);
        let picture = still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
        (picture.concat(), stage.spent(&gpu).tally.draws)
    };
    let (left, draws) = shot(vec![sheet(), low], 0b01);
    let (alone, fewest) = shot(vec![low], 0);
    let (both, _) = shot(vec![sheet(), low], 0);
    assert_eq!(draws, fewest, "a picture is mirrored for nobody");
    let (same, other) = (apart(&left, &alone), apart(&both, &alone));
    assert!(same.1 <= 1, "not as the lower one alone: {same:?}");
    assert!(other.0 > 0.5, "the upper one shows nothing: {other:?}");
}

/// What no water could show is left out of the mirrored pictures, not out of the scene.
#[test]
fn an_unmirrored_thing_is_seen_but_not_mirrored() {
    let Some(gpu) = gpu() else { return };
    let view = over();
    let shot = |layer: Layer| {
        let mut scene = Pond::new(Vec::new(), STILL);
        scene.props.add(0, layer, mesh::block(0.0), tower());
        seen(&gpu, &mut scene, view)
    };
    let (shown, kept) = (shot(Layer::Bare), shot(Layer::Unmirrored));
    let at = |p: &[u8], spot: Vec3| level_at(p, &view, spot);
    assert!((at(&shown, TOP) - at(&kept, TOP)).abs() < 2.0, "the thing");
    let (bright, none) = (at(&shown, mirrored(TOP)), at(&kept, mirrored(TOP)));
    assert!(bright > none + 30.0, "{bright} mirrored, {none} without");
}

/// A model in that layer is left out as a plain thing is: one draw less, for the mirror's.
#[test]
fn an_unmirrored_model_costs_no_mirrored_draw() {
    let Some(gpu) = gpu() else { return };
    let cube = Arc::new(Model::from_glb(include_bytes!("models/box.glb")).expect("a model"));
    let shot = |layer: Layer| {
        let mut scene = Pond::new(Vec::new(), STILL);
        let stood = thing(Vec3::splat(0.5), vec3(0.0, 0.2, -6.0), Vec3::ONE);
        scene.props.add_model(0, layer, cube.clone(), vec![stood]);
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = now(&scene, &setting, &sound);
        let picture = still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
        (picture.concat(), stage.spent(&gpu).tally.draws)
    };
    let (shown, all) = shot(Layer::Bare);
    let (kept, fewer) = shot(Layer::Unmirrored);
    assert_eq!(fewer + 1, all, "the mirrored picture's draw");
    assert!(apart(&shown, &kept).0 > 0.1, "the model is not mirrored");
}

/// Levels of 255 from one row's mean to the next that no soft dimming reaches. On NVIDIA
/// 0.55; with the corners' darkening lying on the water from below 8.3.
const LINE: f32 = 1.0;

/// The shafts under water are soft: a step from pixel to pixel is a pattern of the sum, not
/// of the light.
#[test]
fn shafts_have_no_grid_of_their_own() {
    let Some(gpu) = gpu() else { return };
    let view = head(vec3(0.0, -3.0, 0.0), 0.2);
    let shot = |web: f32| {
        let stuff = Stuffed {
            web,
            absorb: 0.06,
            murk: 0.04,
            sun: (vec3(0.3, 1.0, -0.3), 4.0),
            ..STILL
        };
        seen(&gpu, &mut Pond::new(Vec::new(), stuff), view)
    };
    // The shafts alone: the grain of the development is the same in both.
    let (dark, lit) = (shot(0.0), shot(1.0));
    let (wide, high) = (SIZE[0] as usize, SIZE[1] as usize);
    let light: Vec<f32> = (0..wide * high)
        .map(|i| f32::from(lit[i * 4 + 1]) - f32::from(dark[i * 4 + 1]))
        .collect();
    let (mut rough, mut sum) = (0.0, 0.0);
    for (x, y) in (2..wide - 2).flat_map(|x| (2..high - 2).map(move |y| (x, y))) {
        let around = (0..25).map(|k| light[(y + k / 5 - 2) * wide + x + k % 5 - 2]);
        rough += (light[y * wide + x] - around.sum::<f32>() / 25.0).abs();
        sum += light[y * wide + x];
    }
    let count = ((wide - 4) * (high - 4)) as f32;
    let (rough, mean) = (rough / count, sum / count);
    println!("shafts: {mean} bright on average, {rough} from pixel to pixel");
    assert!(mean > 8.0, "no shafts: {mean}");
    // On NVIDIA 0.53; with the shafts' looks dithered from pixel to pixel 13.
    assert!(rough < 0.6, "{rough} levels from one pixel to the next");

    // A level surface seen from under it has no corner anywhere: from row to row the water
    // dims softly, no line runs across it.
    let row = |y: usize| {
        let of_row = dark[y * wide * 4..(y + 1) * wide * 4].chunks(4);
        of_row.map(|p| f32::from(p[1])).sum::<f32>() / wide as f32
    };
    let line = (10..high - 11).map(|y| (row(y + 1) - row(y)).abs());
    let line = line.fold(0.0, f32::max);
    println!("shafts: {line} levels from one row to the next");
    assert!(line < LINE, "a line across the water: {line} levels");
}

/// From below the waves bend what the surface mirrors, but a thin thing stays one stroke
/// and does not curl up into worms.
#[test]
fn thin_things_do_not_curl_up_in_the_surface() {
    let Some(gpu) = gpu() else { return };
    // Thin posts, all below the eye: above the horizon there are only their reflections.
    let posts: Vec<Thing> = (0..9)
        .map(|i| {
            let at = vec3(i as f32 * 0.8 - 3.2, -4.0, -5.0 - (i % 3) as f32);
            thing(vec3(0.06, 1.8, 0.06), at, Vec3::ONE).glow(6.0)
        })
        .collect();
    let view = head(vec3(0.0, -2.5, 0.0), 0.35);
    // Edges above the horizon: pixels far brighter or darker than the one to their left.
    let edges = |stuff: Stuffed| {
        let picture = seen(&gpu, &mut Pond::new(posts.clone(), stuff), view);
        let wide = SIZE[0] as usize;
        (0..wide * SIZE[1] as usize / 2)
            .filter(|i| i % wide > 0)
            .filter(|i| picture[i * 4 + 1].abs_diff(picture[i * 4 - 3]) > 20)
            .count()
    };
    let still_ = edges(STILL);
    let waved = edges(Stuffed {
        swell: 0.07,
        ripple: 0.12,
        ..STILL
    });
    println!("posts: {still_} edges in still water, {waved} in waves");
    assert!(still_ > 40, "no reflection: {still_}");
    assert!(waved * 5 < still_ * 8, "{waved} edges from {still_}");
}

/// A pause stands still: the scene's clock moves the water, the stage's time does not.
#[test]
fn a_pause_stands_still() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed {
        sky: 0.4,
        web: 1.0,
        sun: (vec3(0.3, 1.0, -0.3), 2.0),
        ..ROUGH
    };
    for view in [over(), head(vec3(0.0, -1.0, 0.0), 0.3)] {
        let mut scene = Pond::new(tower(), stuff);
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let mut at = |time: f32| {
            let mut now = now(&scene, &setting, &sound);
            now.time = time;
            still(&gpu, &mut stage, &[view], SIZE, &now)
                .expect("a picture")
                .remove(0)
        };
        // Whole seconds: the grain of the development is the same.
        assert!(at(2.0) == at(57.0), "the water moved in a pause");
    }
}

/// Clouds, swarms and models in a scene with water: one shader, and it is drawn.
#[test]
fn it_shares_the_scene_with_the_rest() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed { sky: 0.05, ..STILL };
    let model = Model::from_glb(include_bytes!("models/box.glb")).expect("a model");
    let model = std::sync::Arc::new(model);
    let mut scene = Pond::new(Vec::new(), stuff);
    let group = scene.props.add_model(0, Layer::Solid, model, Vec::new());
    scene.props.insert(
        group,
        thing(Vec3::ONE, vec3(0.0, 1.0, -6.0), Vec3::ONE).glow(6.0),
    );
    let plain = seen(&gpu, &mut scene, over());
    // The model's colours, in the lower half: in the water.
    let coloured = plain[SIZE[0] as usize * 4 * 60..]
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].abs_diff(p[1]) > 40)
        .count();
    assert!(coloured > 50, "no model in the mirror: {coloured} pixels");

    scene.clouds = vec![Cloud {
        at: vec3(0.0, 0.8, -6.0),
        half: Vec3::splat(1.5),
    }];
    scene.swarms = vec![Swarm {
        count: 1,
        body: Body::Light,
    }];
    let full = seen(&gpu, &mut scene, over());
    assert!(
        level_at(&full, &over(), vec3(0.0, 0.6, -3.0)) > 100.0,
        "no particle"
    );
    let (mean, _) = apart(&plain, &full);
    assert!(mean > 1.0, "no cloud: {mean}");
}

#[test]
fn every_tier_shows_it() {
    let Some(gpu) = gpu() else { return };
    let tiers = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
    for quality in tiers {
        let stuff = Stuffed {
            sky: 0.2,
            absorb: 50.0,
            ..STILL
        };
        let mut scene = Pond::new(tower(), stuff);
        let picture = shoot(&gpu, &mut scene, quality, &[over()]).remove(0);
        let at = level_at(&picture, &over(), mirrored(TOP));
        let beside = level_at(&picture, &over(), mirrored(TOP) + Vec3::X * 1.5);
        assert!(beside > 3.0 && beside < 170.0, "{beside}: {quality:?}");
        // PLAIN mirrors the sky alone.
        let shown = at > beside + 30.0;
        assert!(
            shown == (quality != Quality::PLAIN),
            "{at} {beside}: {quality:?}"
        );
    }
}

#[test]
fn two_eyes_see_it_each_from_its_place() {
    let Some(gpu) = gpu() else { return };
    let eyes = over().pair(0.6);
    let scene = || Pond::new(tower(), ROUGH);
    let both = shoot(&gpu, &mut scene(), Quality::HIGH, &eyes);
    assert_ne!(both[0], both[1]);
    let alone = shoot(&gpu, &mut scene(), Quality::HIGH, &eyes[1..]);
    assert!(both[1] == alone[0], "the second eye is not as alone");
}

#[test]
fn from_under_water_the_surface_mirrors_beyond_the_window() {
    let Some(gpu) = gpu() else { return };
    let shot = |pitch: f32| {
        let bed = floor(-3.0, Vec3::ONE).glow(2.0);
        let view = head(vec3(0.0, -1.0, 0.0), pitch);
        let picture = seen(&gpu, &mut Pond::new(vec![bed], STILL), view);
        let way = view.turned * Vec3::NEG_Z;
        level_at(&picture, &view, view.at + way * 2.0)
    };
    // 65 degrees from the vertical: beyond 48.6, all of it mirrored. Straight up: the dark sky.
    let (flat, up) = (shot(0.45), shot(1.5));
    assert!(flat > 150.0 && up < 60.0, "{flat} flat, {up} up");
}

#[test]
fn the_eye_in_the_surface_is_no_accident() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed { sky: 0.5, ..ROUGH };
    for height in [0.0, 1e-5, -1e-5, 0.03, -0.03] {
        let view = head(vec3(0.0, height, 0.0), 0.0);
        let mut scene = Pond::new(tower(), stuff);
        let picture = seen(&gpu, &mut scene, view);
        let light = luminance(&picture);
        assert!(light > 0.02 && light < 0.9, "{light} at {height}");
    }
}

#[test]
fn nonsense_does_not_reach_the_picture() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed { sky: 0.5, ..STILL };
    let clear = seen(&gpu, &mut Pond::new(Vec::new(), stuff), over());
    for lie in [f32::NAN, f32::INFINITY, -1e30] {
        let odd = Stuffed {
            swell: lie,
            ripple: lie,
            web: lie,
            absorb: lie,
            murk: lie,
            ..stuff
        };
        let picture = seen(&gpu, &mut Pond::new(Vec::new(), odd), over());
        assert!(level_at(&picture, &over(), vec3(0.0, 3.0, -20.0)) > 50.0);
        let (mean, _) = apart(&clear, &picture);
        println!("{lie}: {mean} off");
        assert!(luminance(&picture) > 0.01, "{lie}: black");
    }
}

#[test]
fn a_small_turn_does_not_make_it_flicker() {
    let Some(gpu) = gpu() else { return };
    let stuff = Stuffed {
        sky: 0.3,
        ripple: 0.3,
        swell: 0.05,
        ..STILL
    };
    let lamps: Vec<_> = (0..9)
        .map(|i| {
            let at = vec3(i as f32 * 8.0 - 32.0, 2.0, -60.0);
            thing(Vec3::splat(1.6), at, Vec3::ONE).glow(8.0)
        })
        .collect();
    let mut scene = Pond::new(lamps, stuff);
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let tenth = over().lens.up * 2.0 / SIZE[1] as f32 * 0.1;
    let mut last: Option<Vec<u8>> = None;
    for step in 0..6 {
        let mut view = head(vec3(0.0, 2.0, 0.0), -0.12);
        view.turned = Quat::from_rotation_y(step as f32 * tenth) * view.turned;
        let now = now(&scene, &setting, &sound);
        let picture = still(&gpu, &mut stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0);
        // Below the horizon: all water.
        let picture = picture[SIZE[0] as usize * 4 * 50..].to_vec();
        if let Some(last) = &last {
            let (mean, most) = apart(last, &picture);
            println!("a tenth of a pixel: mean {mean}, 99th percentile {most}");
            assert!(
                mean < 1.0 && most <= 8,
                "mean {mean}, 99th percentile {most}"
            );
        }
        last = Some(picture);
    }
}

#[test]
fn a_change_of_scenes_carries_it() {
    let Some(gpu) = gpu() else { return };
    let mut old = Pond::dry(tower(), STILL);
    let mut new = Pond::new(tower(), STILL);
    let mut stage = Stage::new(&gpu, &old, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = old.step(0.0, &sound);
    still(
        &gpu,
        &mut stage,
        &[over()],
        SIZE,
        &now(&old, &setting, &sound),
    )
    .expect("a picture");

    for way in 0..2 {
        let loaded = stage.loader(&gpu).load(&new).expect("loaded");
        let how = Change {
            way: Way::Fade,
            seconds: 1.0,
        };
        stage.change(&gpu, loaded, how);
        let (before, after) = (old.step(0.0, &sound), new.step(0.0, &sound));
        let mut at = |time: f32| {
            let mut coming = now(&new, &after, &sound);
            coming.time = time;
            let leaving = now(&old, &before, &sound);
            still_changing(&gpu, &mut stage, &[over()], SIZE, &coming, &leaving)
                .expect("a picture")
                .remove(0)
        };
        at(0.0);
        at(0.5);
        let done = at(2.0);
        let mut fresh = Pond {
            waters: new.waters.clone(),
            stuff: new.stuff,
            props: Props::default(),
            clouds: Vec::new(),
            swarms: Vec::new(),
            drained: 0,
            haze: 0.0,
        };
        fresh.props.add(0, Layer::Solid, mesh::block(0.0), tower());
        assert!(done == seen(&gpu, &mut fresh, over()), "way {way}");
        std::mem::swap(&mut old, &mut new);
    }
}

#[test]
fn a_change_of_quality_is_like_a_stage_built_anew() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Pond::new(tower(), ROUGH);
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    for quality in [Quality::HIGH, Quality::PLAIN, Quality::MIDDLE, Quality::LOW] {
        stage.refine(&gpu, quality);
        let now = now(&scene, &setting, &sound);
        let lived = still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
        let fresh = shoot(&gpu, &mut Pond::new(tower(), ROUGH), quality, &[over()]);
        assert!(lived == fresh, "{quality:?}");
    }
}

#[test]
fn a_released_stage_keeps_no_picture_of_water_or_clouds() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Pond::new(tower(), STILL);
    scene.clouds.push(Cloud {
        at: vec3(0.0, 1.5, -5.0),
        half: Vec3::ONE,
    });
    // The pond's clouds and particles share their code.
    scene.swarms.push(Swarm {
        count: 1,
        body: Body::Light,
    });
    let held = || {
        gpu.finish();
        gpu.device.get_internal_counters().hal.texture_memory.read()
    };
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    stage.release(&gpu);
    let empty = held();

    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = now(&scene, &setting, &sound);
    let mut picture = || still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
    picture();
    let before = picture();
    stage.release(&gpu);
    assert_eq!(held(), empty, "bytes of textures");
    let after = still(&gpu, &mut stage, &[over()], SIZE, &now).expect("a picture");
    assert!(before == after, "another picture");
}

/// The example's four pictures, pounded as hard as it goes.
#[test]
fn the_examples_do_not_flash() {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut scene = Small::new(kind);
        let mut stage = Stage::new(&gpu, &scene, Quality::MIDDLE).expect("a scene");
        let view = kind.view(SIZE[0] as f32 / SIZE[1] as f32);
        let mut ear = Ear::default();
        let mut seen = Vec::new();
        // Five seconds to settle, then two watched.
        for frame in 0..420 {
            let time = frame as f32 * FRAME;
            pound(&mut ear, time);
            let setting = scene.step(FRAME, &ear.sound);
            if frame < 300 {
                continue;
            }
            let now = Now {
                props: scene.props(),
                setting: &setting,
                sound: &ear.sound,
                time,
            };
            let picture = still(&gpu, &mut stage, &[view], SIZE, &now).expect("a picture");
            seen.push(luminance(&picture[0]));
        }
        let worst = worst_swing(&seen);
        println!("{kind:?}: {worst} within a third of a second");
        assert!(worst < MOST, "{kind:?} jumps by {worst}");
    }
}
