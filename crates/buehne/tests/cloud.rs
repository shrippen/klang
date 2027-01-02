//! Density in the air (`shaders/cloud.wgsl`): it swallows, scatters and shines.
// A test that says what it measured.
#![allow(clippy::print_stdout)]

mod common;
#[path = "../examples/clouds/scenes.rs"]
mod scenes;

use std::borrow::Cow;

use common::{FRAME, MOST, gpu, gpu_metered, luminance, pound, worst_swing};
use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::Sun;
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, Cloud, OWN, Scene, Setting, Swarm};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};
use scenes::{Kind, Small};

const SIZE: [u32; 2] = [160, 120];
/// The grain of the development swings by this many levels.
const GRAIN: u8 = 3;

// ---- the scene ----------------------------------------------------------------------------

/// How the stuff in the boxes is shaped (`own[1].x`).
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// The same everywhere.
    Even,
    /// A soft ball.
    Ball,
    /// Lumps of the noise.
    Lumps,
}

#[derive(Clone, Copy)]
struct Stuffed {
    form: Form,
    dense: f32,
    albedo: f32,
    glow: f32,
}

const SOOT: Stuffed = Stuffed {
    form: Form::Even,
    dense: 0.5,
    albedo: 0.0,
    glow: 0.0,
};
const MIST: Stuffed = Stuffed {
    form: Form::Ball,
    dense: 1.5,
    albedo: 0.9,
    glow: 0.0,
};

struct Room {
    clouds: Vec<Cloud>,
    swarms: Vec<Swarm>,
    stuff: Stuffed,
    /// Towards the sun, and how bright it is.
    sun: (Vec3, f32),
    props: Props,
}

fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, colour)
}

/// A wall that shines evenly by itself, filling the view.
fn wall(glow: f32) -> Thing {
    thing(vec3(30.0, 30.0, 0.2), vec3(0.0, 0.0, -8.0), Vec3::ONE).glow(glow)
}

fn boxed(at: Vec3, half: Vec3) -> Cloud {
    Cloud { at, half }
}

impl Room {
    fn new(things: Vec<Thing>, clouds: Vec<Cloud>, stuff: Stuffed) -> Self {
        let mut props = Props::default();
        props.add(0, Layer::Solid, mesh::block(0.0), things);
        Self {
            clouds,
            swarms: Vec::new(),
            stuff,
            sun: (Vec3::Y, 0.0),
            props,
        }
    }

    fn lit_from(mut self, way: Vec3, bright: f32) -> Self {
        self.sun = (way, bright);
        self
    }
}

const CODE: &str = "
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff {
    return Stuff(p.tint.rgb * p.paint * .6 * step(p.stuff.y, 0.), 1., 0., p.tint.rgb * p.stuff.y, p.normal);
}
fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
";

const STUFF: &str = "
fn cloud(c: u32, at: vec3f) -> Puff {
    var dense = frame.own[0].x;
    if frame.own[1].x == 1. { dense *= smoothstep(1., .5, length(inside(c, at))); }
    if frame.own[1].x == 2. {
        dense *= smoothstep(.45, .75, tufts(at * .35).x) * soft_box(c, at, .2);
    }
    return Puff(dense, vec3f(frame.own[0].y), vec3f(frame.own[0].z));
}
";

/// One particle, standing at `own[2]`.
const GRAIN_CODE: &str = "
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    return Grain(frame.own[2].xyz, 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.2, vec3f(3.), 1., 0.); }
";

/// Where the particle stands.
const BEHIND: Vec3 = vec3(0.0, 0.0, -7.0);

impl Scene for Room {
    fn shader(&self) -> Cow<'static, str> {
        let mut code = CODE.to_string();
        if !self.clouds.is_empty() {
            code.push_str(STUFF);
        }
        if !self.swarms.is_empty() {
            code.push_str(GRAIN_CODE);
        }
        code.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        let stuff = self.stuff;
        own[0] = Vec4::new(stuff.dense, stuff.albedo, stuff.glow, 0.0);
        own[1].x = stuff.form as u32 as f32;
        own[2] = BEHIND.extend(0.0);
        Setting {
            sun: Sun {
                way: self.sun.0,
                colour: Vec3::splat(self.sun.1),
                beams: 0.0,
                about: vec3(0.0, 0.0, -5.0),
                radius: 8.0,
            },
            sky: Vec3::splat(0.02),
            ground: Vec3::splat(0.02),
            lamps: Vec::new(),
            own,
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air: Air {
                haze: Haze {
                    colour: Vec3::ZERO,
                    density: 0.0,
                    height: 10.0,
                },
                ..Default::default()
            },
        }
    }
}

// ---- looking ------------------------------------------------------------------------------

fn head() -> View {
    View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn now<'a>(scene: &'a Room, setting: &'a Setting, sound: &'a Sound) -> Now<'a> {
    Now {
        props: scene.props(),
        setting,
        sound,
        time: 0.0,
    }
}

fn shoot(gpu: &Gpu, scene: &mut Room, quality: Quality, views: &[View]) -> Vec<Vec<u8>> {
    let mut stage = Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = now(scene, &setting, &sound);
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture")
}

fn seen(gpu: &Gpu, scene: &mut Room) -> Vec<u8> {
    shoot(gpu, scene, Quality::HIGH, &[head()]).remove(0)
}

/// Mean green of 7 by 7 pixels around the pixel.
fn level(picture: &[u8], x: u32, y: u32) -> f32 {
    let mut sum = 0.0;
    for (dx, dy) in (0..7).flat_map(|x| (0..7).map(move |y| (x, y))) {
        let i = ((y + dy - 3) * SIZE[0] + x + dx - 3) as usize * 4;
        sum += f32::from(picture[i + 1]);
    }
    sum / 49.0
}

/// Where `at` of the scene is seen.
fn level_at(picture: &[u8], view: &View, at: Vec3) -> f32 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as u32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as u32;
    level(picture, x, y)
}

const MIDDLE: [u32; 2] = [SIZE[0] / 2, SIZE[1] / 2];

fn centre(picture: &[u8]) -> f32 {
    level(picture, MIDDLE[0], MIDDLE[1])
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

// ---- tests --------------------------------------------------------------------------------

/// What comes through `depth` metres of density `dense` is what `exp(-dense * depth)` of
/// the wall's light looks like.
#[test]
fn density_swallows_after_beer_lambert() {
    let Some(gpu) = gpu() else { return };
    for (dense, depth) in [(0.5, 1.0), (0.5, 2.0), (1.5, 1.0), (0.25, 4.0)] {
        let cloud = boxed(vec3(0.0, 0.0, -5.0), vec3(3.0, 3.0, depth * 0.5));
        let stuff = Stuffed { dense, ..SOOT };
        let mut scene = Room::new(vec![wall(1.0)], vec![cloud], stuff);
        let through = centre(&seen(&gpu, &mut scene));
        let left = (-dense * depth).exp();
        let mut dimmed = Room::new(vec![wall(left)], Vec::new(), SOOT);
        let wanted = centre(&seen(&gpu, &mut dimmed));
        assert!(
            (through - wanted).abs() < 3.0,
            "{dense} over {depth} m: {through}, wanted {wanted}"
        );
    }
}

/// A thing in front of the smoke keeps its light up to its edge, one behind loses it, and
/// the edge has no rim of its own.
#[test]
fn a_thing_before_it_is_not_covered() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, 0.0, -5.0), vec3(4.0, 4.0, 1.0));
    let block = |z: f32| {
        thing(
            vec3(0.5, 1.3, 0.1) * (-z / 3.0),
            vec3(0.0, 0.0, z),
            Vec3::ONE,
        )
    };
    let pictures =
        |things: Vec<Thing>, clouds: Vec<Cloud>| seen(&gpu, &mut Room::new(things, clouds, SOOT));
    let front = block(-3.0).glow(0.05);
    let clear = pictures(vec![wall(1.0), front], Vec::new());
    let bare = pictures(vec![wall(1.0)], Vec::new());
    let smoked = pictures(vec![wall(1.0)], vec![cloud]);
    let both = pictures(vec![wall(1.0), front], vec![cloud]);

    // The thing filling the view: what each pixel of it looks like, darkened corners and all.
    let all = thing(vec3(30.0, 30.0, 0.1), vec3(0.0, 0.0, -3.0), Vec3::ONE).glow(0.05);
    let full = pictures(vec![wall(1.0), all], Vec::new());
    let mut thing_pixels = 0;
    let mut worst = 0;
    for i in (1..both.len()).step_by(4) {
        let (a, w, b, out) = (clear[i], bare[i], smoked[i], both[i]);
        // Fully on the thing, fully beside it, or on its edge: then between the thing and
        // the smoked wall behind it, never brighter than without smoke.
        let (low, high) = if a.abs_diff(full[i]) <= GRAIN {
            thing_pixels += 1;
            (a, a)
        } else if a.abs_diff(w) <= GRAIN {
            (b, b)
        } else {
            (full[i].min(b), a.max(b))
        };
        worst = worst.max(low.saturating_sub(out).max(out.saturating_sub(high)));
    }
    assert!(thing_pixels > 500, "{thing_pixels} pixels of the thing");
    assert!(worst <= 6, "{worst} levels off: a rim");

    let behind = block(-7.0).glow(0.05);
    let far = pictures(vec![wall(1.0), behind], Vec::new());
    let far_smoked = pictures(vec![wall(1.0), behind], vec![cloud]);
    assert!(centre(&far_smoked) < centre(&far) * 0.8);
}

#[test]
fn light_from_behind_brightens_the_rim() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, 0.0, -5.0), Vec3::splat(1.5));
    let lit = |way: Vec3| {
        let mut scene = Room::new(Vec::new(), vec![cloud], MIST).lit_from(way, 1.0);
        let picture = seen(&gpu, &mut scene);
        let rim = level_at(&picture, &head(), vec3(0.9, 0.0, -5.0));
        (rim, centre(&picture))
    };
    let (back, core) = lit(vec3(0.0, 0.15, -1.0));
    let (front, _) = lit(vec3(0.0, 0.15, 1.0));
    assert!(
        back > front * 1.3,
        "rim {back} against the light, {front} with it"
    );
    assert!(back > core, "rim {back}, core {core}");
}

#[test]
fn a_things_shadow_falls_into_it() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, -0.5, -5.0), vec3(3.0, 0.8, 1.0));
    // Out of sight above the left half.
    let roof = thing(vec3(1.6, 0.2, 3.0), vec3(-1.3, 3.0, -5.0), Vec3::ONE);
    let stuff = Stuffed {
        form: Form::Even,
        dense: 0.8,
        ..MIST
    };
    let mut scene = Room::new(vec![roof], vec![cloud], stuff).lit_from(Vec3::Y, 2.0);
    let picture = seen(&gpu, &mut scene);
    let under = level_at(&picture, &head(), vec3(-1.3, -0.5, -4.0));
    let beside = level_at(&picture, &head(), vec3(1.3, -0.5, -4.0));
    assert!(
        beside > under * 1.4,
        "{under} under the roof, {beside} beside"
    );
}

#[test]
fn the_ground_under_it_is_darker() {
    let Some(gpu) = gpu() else { return };
    let floor = thing(vec3(20.0, 0.2, 20.0), vec3(0.0, -1.6, -6.0), Vec3::ONE);
    let cloud = boxed(vec3(-1.5, 1.6, -6.0), vec3(1.2, 0.4, 2.0));
    let stuff = Stuffed { dense: 3.0, ..SOOT };
    let mut scene = Room::new(vec![floor], vec![cloud], stuff).lit_from(Vec3::Y, 2.0);
    let picture = seen(&gpu, &mut scene);
    let under = level_at(&picture, &head(), vec3(-1.5, -1.5, -6.0));
    let beside = level_at(&picture, &head(), vec3(1.5, -1.5, -6.0));
    assert!(beside > under * 1.4, "{under} under it, {beside} beside");
}

#[test]
fn fire_shines_by_itself() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, 0.0, -5.0), Vec3::splat(1.0));
    let stuff = Stuffed { glow: 0.6, ..SOOT };
    let picture = seen(&gpu, &mut Room::new(Vec::new(), vec![cloud], stuff));
    assert!(centre(&picture) > 80.0, "{}", centre(&picture));
    assert!(level(&picture, 8, 8) < 10.0, "it shines beside its box");
}

#[test]
fn no_clouds_cost_nothing() {
    let Some(gpu) = gpu_metered() else { return };
    let spent = |clouds: Vec<Cloud>| {
        let mut scene = Room::new(vec![wall(1.0)], clouds, SOOT);
        let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
        stage.meter(&gpu);
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        still(
            &gpu,
            &mut stage,
            &[head()],
            SIZE,
            &now(&scene, &setting, &sound),
        )
        .expect("a picture");
        stage.spent(&gpu)
    };
    let without = spent(Vec::new());
    let with = spent(vec![boxed(vec3(0.0, 0.0, -5.0), Vec3::ONE)]);
    let ours = |name: &str| name.starts_with("cloud");
    assert!(
        !without.passes.iter().any(|p| ours(p.0)),
        "{:?}",
        without.passes
    );
    if !with.passes.is_empty() {
        assert!(with.passes.iter().any(|p| ours(p.0)), "{:?}", with.passes);
    }
    assert!(with.tally.draws > without.tally.draws);
}

fn lumpy() -> Room {
    let cloud = boxed(vec3(0.0, 0.0, -5.0), vec3(2.5, 1.5, 1.5));
    let stuff = Stuffed {
        form: Form::Lumps,
        dense: 2.5,
        ..MIST
    };
    Room::new(vec![wall(0.2)], vec![cloud], stuff).lit_from(vec3(0.6, 0.7, 0.3), 1.0)
}

#[test]
fn twice_the_steps_look_almost_the_same() {
    let Some(gpu) = gpu() else { return };
    let mut fine = Quality::HIGH;
    fine.haze *= 2;
    let few = seen(&gpu, &mut lumpy());
    let many = shoot(&gpu, &mut lumpy(), fine, &[head()]).remove(0);
    let (mean, most) = apart(&few, &many);
    println!("steps doubled: mean {mean}, 99th percentile {most}");
    assert!(
        mean < 1.5 && most <= 8,
        "mean {mean}, 99th percentile {most}"
    );
}

#[test]
fn every_tier_shows_it() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, 0.0, -5.0), vec3(3.0, 3.0, 1.0));
    let tiers = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
    for quality in tiers {
        let mut scene = Room::new(vec![wall(1.0)], vec![cloud], SOOT);
        let through = centre(&shoot(&gpu, &mut scene, quality, &[head()])[0]);
        let mut dimmed = Room::new(vec![wall((-1.0f32).exp())], Vec::new(), SOOT);
        let wanted = centre(&shoot(&gpu, &mut dimmed, quality, &[head()])[0]);
        assert!(
            (through - wanted).abs() < 5.0,
            "{through}, wanted {wanted}: {quality:?}"
        );
    }
}

#[test]
fn two_eyes_see_it_each_from_its_place() {
    let Some(gpu) = gpu() else { return };
    let eyes = head().pair(0.6);
    let both = shoot(&gpu, &mut lumpy(), Quality::HIGH, &eyes);
    assert_ne!(both[0], both[1]);
    // Each as if it were drawn alone, but for the light, lit as the first sees it.
    let alone = shoot(&gpu, &mut lumpy(), Quality::HIGH, &eyes[1..]);
    let (mean, most) = apart(&both[1], &alone[0]);
    assert!(
        mean < 1.5 && most <= 10,
        "mean {mean}, 99th percentile {most}"
    );
}

#[test]
fn from_inside_only_what_is_ahead_swallows() {
    let Some(gpu) = gpu() else { return };
    let cloud = boxed(vec3(0.0, 0.0, 0.0), vec3(3.0, 3.0, 2.0));
    let mut scene = Room::new(vec![wall(1.0)], vec![cloud], SOOT);
    let through = centre(&seen(&gpu, &mut scene));
    let mut dimmed = Room::new(vec![wall((-1.0f32).exp())], Vec::new(), SOOT);
    let wanted = centre(&seen(&gpu, &mut dimmed));
    assert!((through - wanted).abs() < 3.0, "{through}, wanted {wanted}");
}

/// Nonsense from a scene costs the nonsense, not the picture.
#[test]
fn nonsense_does_not_reach_the_picture() {
    let Some(gpu) = gpu() else { return };
    let clear = seen(&gpu, &mut Room::new(vec![wall(1.0)], Vec::new(), SOOT));
    let odd = [
        boxed(vec3(0.0, 0.0, -5.0), Vec3::ZERO),
        boxed(vec3(0.0, 0.0, -5.0), Vec3::ONE),
    ];
    let lies = [
        (f32::NAN, 1.0, 0.0),
        (-3.0, 1.0, 0.0),
        (f32::INFINITY, 0.5, f32::NAN),
        (0.0, f32::NAN, f32::INFINITY),
    ];
    for (dense, albedo, glow) in lies {
        let stuff = Stuffed {
            form: Form::Even,
            dense,
            albedo,
            glow,
        };
        let mut scene = Room::new(vec![wall(1.0)], odd.to_vec(), stuff).lit_from(Vec3::Y, 1.0);
        let picture = seen(&gpu, &mut scene);
        let beside = level(&picture, 8, 8);
        assert!(
            (beside - level(&clear, 8, 8)).abs() < 2.0,
            "{dense}: {beside}"
        );
        assert!(centre(&picture) > 0.0, "{dense} {albedo} {glow}: black");
    }
}

#[test]
fn a_small_turn_does_not_make_it_flicker() {
    let Some(gpu) = gpu() else { return };
    let mut scene = lumpy();
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    // A tenth of a pixel each.
    let tenth = head().lens.up * 2.0 / SIZE[1] as f32 * 0.1;
    let mut last: Option<Vec<u8>> = None;
    for step in 0..10 {
        let mut view = head();
        view.turned = Quat::from_rotation_y(step as f32 * tenth);
        let now = now(&scene, &setting, &sound);
        let picture = still(&gpu, &mut stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0);
        if let Some(last) = &last {
            let (mean, most) = apart(last, &picture);
            println!("a tenth of a pixel: mean {mean}, 99th percentile {most}");
            assert!(
                mean < 1.0 && most <= 5,
                "mean {mean}, 99th percentile {most}"
            );
        }
        last = Some(picture);
    }
}

#[test]
fn a_particle_behind_it_is_dimmed_one_before_it_not() {
    let Some(gpu) = gpu() else { return };
    let shot = |clouds: Vec<Cloud>| {
        let mut scene = Room::new(Vec::new(), clouds, Stuffed { dense: 1.0, ..SOOT });
        scene.swarms = vec![Swarm {
            count: 1,
            body: Body::Light,
        }];
        let picture = seen(&gpu, &mut scene);
        level_at(&picture, &head(), BEHIND)
    };
    let clear = shot(Vec::new());
    let behind = shot(vec![boxed(vec3(0.0, 0.0, -5.0), Vec3::ONE)]);
    let before = shot(vec![boxed(vec3(0.0, 0.0, -11.0), Vec3::splat(3.0))]);
    assert!(clear > 60.0, "no particle: {clear}");
    assert!(behind < clear * 0.6, "{behind} behind, {clear} clear");
    assert!(
        (before - clear).abs() < 3.0,
        "{before} before, {clear} clear"
    );
}

#[test]
fn a_change_of_scenes_carries_it() {
    let Some(gpu) = gpu() else { return };
    let thick = || {
        let cloud = boxed(vec3(0.0, 0.0, -5.0), vec3(3.0, 3.0, 1.0));
        Room::new(vec![wall(1.0)], vec![cloud], SOOT)
    };
    let (mut old, mut new) = (Room::new(vec![wall(1.0)], Vec::new(), SOOT), thick());
    let mut stage = Stage::new(&gpu, &old, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = old.step(0.0, &sound);
    let clear = still(
        &gpu,
        &mut stage,
        &[head()],
        SIZE,
        &now(&old, &setting, &sound),
    )
    .expect("a picture")
    .remove(0);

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
        let views = [head()];
        still_changing(&gpu, &mut stage, &views, SIZE, &coming, &leaving)
            .expect("a picture")
            .remove(0)
    };
    at(0.0);
    let half = centre(&at(0.5));
    let done = centre(&at(2.0));
    let fresh = centre(&seen(&gpu, &mut thick()));
    assert!((done - fresh).abs() < 2.0, "{done}, fresh {fresh}");
    assert!(half > done + 5.0 && half < centre(&clear) - 5.0, "{half}");
}

/// The quality changes while it runs: the textures follow.
#[test]
fn a_change_of_quality_is_like_a_stage_built_anew() {
    let Some(gpu) = gpu() else { return };
    let mut scene = lumpy();
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).expect("a scene");
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    for quality in [Quality::HIGH, Quality::PLAIN, Quality::MIDDLE, Quality::LOW] {
        stage.refine(&gpu, quality);
        let now = now(&scene, &setting, &sound);
        let lived = still(&gpu, &mut stage, &[head()], SIZE, &now).expect("a picture");
        let fresh = shoot(&gpu, &mut lumpy(), quality, &[head()]);
        assert!(lived == fresh, "{quality:?}");
    }
}

/// The example's four pictures, pounded as hard as it goes: lightning, flames and drops
/// must not flash the picture.
#[test]
fn the_examples_do_not_flash() {
    let Some(gpu) = gpu() else { return };
    for kind in Kind::ALL {
        let mut scene = Small::new(kind);
        let mut stage = Stage::new(&gpu, &scene, Quality::MIDDLE).expect("a scene");
        let view = kind.view(SIZE[0] as f32 / SIZE[1] as f32);
        let mut ear = Ear::default();
        let mut seen = Vec::new();
        // Five seconds to fill the air, then two watched.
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
