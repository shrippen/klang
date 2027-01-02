//! The core draws a plain scene without a window: light, shadow, glow, two eyes. Runs on
//! any Vulkan driver, the one in software included (`common::gpu`).

mod common;

use std::borrow::Cow;

use common::gpu;
use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Lamp, Sun};
use klang_buehne::mesh::{self, hash};
use klang_buehne::pick::{Picker, Ray, Role};
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];

/// A grey floor and a block hovering above it.
struct Table {
    lamps: Vec<Lamp>,
    sun: f32,
    props: Props,
    /// What the scene's surface leaves out, in WGSL.
    cut: &'static str,
}

fn thing(size: Vec3, at: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, Vec3::splat(0.6))
}

const FLOOR: (Vec3, Vec3) = (vec3(20.0, 0.2, 20.0), vec3(0.0, -1.1, -6.0));
const BLOCK: (Vec3, Vec3) = (vec3(1.0, 0.2, 1.0), vec3(0.0, 0.6, -5.0));

impl Table {
    fn new(lamps: Vec<Lamp>, sun: f32) -> Self {
        let mut props = Props::default();
        let things = vec![thing(FLOOR.0, FLOOR.1), thing(BLOCK.0, BLOCK.1)];
        props.add(0, Layer::Solid, mesh::block(0.02), things);
        Self {
            lamps,
            sun,
            props,
            cut: "",
        }
    }
}

impl Scene for Table {
    fn shader(&self) -> Cow<'static, str> {
        let shader = "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            CUT
            return Stuff(p.tint.rgb * p.paint, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        ";
        shader.replace("CUT", self.cut).into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: vec3(0.0, 1.0, 0.001),
                colour: Vec3::splat(self.sun),
                beams: 0.0,
                about: vec3(0.0, 0.0, -5.0),
                radius: 12.0,
            },
            sky: Vec3::splat(0.05),
            ground: Vec3::splat(0.05),
            lamps: self.lamps.clone(),
            own: [Vec4::ZERO; OWN],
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

fn head() -> View {
    View {
        at: vec3(0.0, 0.4, 0.0),
        turned: Quat::from_rotation_x(-0.2),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn shoot(gpu: &Gpu, scene: &mut Table, quality: Quality, views: &[View]) -> Vec<Vec<u8>> {
    let mut stage = Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture")
}

/// How bright the picture is where `at` of the scene is seen (mean of 5 by 5 pixels).
fn bright(picture: &[u8], view: &View, at: Vec3) -> f32 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as i32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as i32;
    let mut sum = 0.0;
    for (dx, dy) in (-2..3).flat_map(|x| (-2..3).map(move |y| (x, y))) {
        let i = ((y + dy) * SIZE[0] as i32 + x + dx) as usize * 4;
        sum += f32::from(picture[i + 1]);
    }
    sum / 25.0
}

const UNDER: Vec3 = vec3(0.0, -1.0, -5.0);
const BESIDE: Vec3 = vec3(1.6, -1.0, -5.0);

#[test]
fn the_sun_throws_a_shadow_at_every_quality() {
    let Some(gpu) = gpu() else { return };
    let tiers = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
    for quality in tiers {
        let mut scene = Table::new(Vec::new(), 2.0);
        let picture = &shoot(&gpu, &mut scene, quality, &[head()])[0];
        let (under, beside) = (
            bright(picture, &head(), UNDER),
            bright(picture, &head(), BESIDE),
        );
        assert!(
            beside > under * 1.8,
            "{under} under, {beside} beside: {quality:?}"
        );
    }
}

// The depth drawn first must leave out the same, or there is a hole.
#[test]
fn behind_what_a_surface_leaves_out_stands_the_next() {
    let Some(gpu) = gpu() else { return };
    let at = |cut, quality| {
        let mut scene = Table::new(Vec::new(), 2.0);
        let wall = thing(vec3(8.0, 6.0, 0.2), vec3(0.0, 1.0, -8.0));
        scene
            .props
            .add(0, Layer::Solid, mesh::block(0.02), vec![wall]);
        scene.cut = cut;
        let picture = &shoot(&gpu, &mut scene, quality, &[head()])[0];
        bright(picture, &head(), BLOCK.1)
    };
    // the block, not the wall behind it
    let cut = "if p.at.z > -6. && p.at.y > 0. { discard; }";
    for quality in [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN] {
        let (whole, left_out) = (at("", quality), at(cut, quality));
        let all = at("if p.at.z > -7.5 { discard; }", quality);
        assert!(
            (left_out - all).abs() < 3.0 && all > 10.0,
            "{left_out} where the block is left out, {all} the wall, {whole} the block: {quality:?}"
        );
    }
}

#[test]
fn a_spot_throws_a_shadow_and_ends_at_its_cone() {
    let Some(gpu) = gpu() else { return };
    let tiers = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
    for quality in tiers.into_iter().filter(|q| q.spots > 0) {
        spot_shadow(&gpu, quality);
    }
}

fn spot_shadow(gpu: &Gpu, quality: Quality) {
    let spot = Lamp::spot(
        vec3(0.0, 4.0, -5.0),
        12.0,
        Vec3::splat(60.0),
        Vec3::NEG_Y,
        0.5,
    );
    let mut scene = Table::new(vec![spot], 0.0);
    let picture = &shoot(gpu, &mut scene, quality, &[head()])[0];
    let at = |x: f32| bright(picture, &head(), vec3(x, -1.0, -5.0));
    assert!(
        at(1.3) > at(0.0) * 1.5,
        "{} lit, {} in shadow: {quality:?}",
        at(1.3),
        at(0.0)
    );
    assert!(
        at(1.3) > at(3.6) * 1.5,
        "{} lit, {} outside: {quality:?}",
        at(1.3),
        at(3.6)
    );
}

#[test]
fn two_eyes_see_the_same_scene_from_two_places() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Table::new(Vec::new(), 2.0);
    let eyes = head().pair(0.4);
    let pictures = shoot(&gpu, &mut scene, Quality::MIDDLE, &eyes);
    assert_ne!(pictures[0], pictures[1]);
    for (picture, eye) in pictures.iter().zip(&eyes) {
        assert!(bright(picture, eye, BESIDE) > bright(picture, eye, UNDER) * 1.8);
    }
}

#[test]
fn the_same_moment_is_the_same_picture() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Table::new(Vec::new(), 2.0);
    let first = shoot(&gpu, &mut scene, Quality::HIGH, &[head()]);
    assert_eq!(first, shoot(&gpu, &mut scene, Quality::HIGH, &[head()]));
}

// ---- things that come, go and move --------------------------------------------------------

/// The block of `Table::new`, and where it may stand instead.
const ASIDE: Vec3 = vec3(1.6, 0.6, -5.0);

fn block_id() -> Id {
    Id::new(0, 1)
}

fn floor_only() -> Table {
    let mut scene = Table::new(Vec::new(), 2.0);
    scene.props.remove(block_id());
    scene
}

/// What a stage built now shows of the scene.
fn fresh(gpu: &Gpu, scene: &mut Table, quality: Quality) -> Vec<u8> {
    shoot(gpu, scene, quality, &[head()]).remove(0)
}

fn stage(gpu: &Gpu, scene: &Table) -> Stage {
    Stage::new(gpu, scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"))
}

/// The next picture of a stage that stays while its scene changes.
fn next(gpu: &Gpu, stage: &mut Stage, scene: &mut Table) -> Vec<u8> {
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, stage, &[head()], SIZE, &now)
        .expect("a picture")
        .remove(0)
}

/// Pictures are too long to print.
#[track_caller]
fn same(a: &[u8], b: &[u8]) {
    let off = a.iter().zip(b).filter(|(a, b)| a != b).count();
    assert!(a.len() == b.len() && off == 0, "{off} values differ");
}

/// The floor under the block is in its shadow.
fn shaded(picture: &[u8], under: Vec3, lit: Vec3) -> bool {
    bright(picture, &head(), lit) > bright(picture, &head(), under) * 1.8
}

fn towards(at: Vec3) -> Ray {
    Ray::new(head().at, at - head().at)
}

fn picked(picker: &Picker, at: Vec3) -> Option<Id> {
    picker
        .pick(towards(at), 0.0, |_| Role::Grab)
        .map(|h| h.id())
}

#[test]
fn an_added_thing_is_seen_and_throws_a_shadow() {
    let Some(gpu) = gpu() else { return };
    let mut scene = floor_only();
    let mut stage = stage(&gpu, &scene);
    let before = next(&gpu, &mut stage, &mut scene);
    assert!(!shaded(&before, UNDER, BESIDE));

    scene.props.insert(0, thing(BLOCK.0, BLOCK.1));
    let after = next(&gpu, &mut stage, &mut scene);
    assert!(shaded(&after, UNDER, BESIDE), "no shadow");
    same(&after, &fresh(&gpu, &mut scene, Quality::HIGH));
}

#[test]
fn a_removed_thing_is_gone_with_its_shadow() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Table::new(Vec::new(), 2.0);
    let mut stage = stage(&gpu, &scene);
    next(&gpu, &mut stage, &mut scene);

    scene.props.remove(block_id());
    let after = next(&gpu, &mut stage, &mut scene);
    assert!(!shaded(&after, UNDER, BESIDE), "the shadow stays");
    same(&after, &fresh(&gpu, &mut floor_only(), Quality::HIGH));
}

#[test]
fn a_moved_thing_is_seen_and_picked_at_its_new_place() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Table::new(Vec::new(), 2.0);
    let mut stage = stage(&gpu, &scene);
    let mut picker = Picker::new(&scene.props);
    next(&gpu, &mut stage, &mut scene);
    assert_eq!(picked(&picker, BLOCK.1), Some(block_id()));

    scene.props.set(block_id(), thing(BLOCK.0, ASIDE));
    picker.follow(&scene.props);
    let after = next(&gpu, &mut stage, &mut scene);
    assert!(shaded(&after, BESIDE, UNDER), "the shadow stays behind");
    same(&after, &fresh(&gpu, &mut scene, Quality::HIGH));
    assert_eq!(picked(&picker, ASIDE), Some(block_id()));
    assert_ne!(picked(&picker, BLOCK.1), Some(block_id()));
}

/// A small thing hovering somewhere over the floor, the same for the same `n`.
fn mote(n: f32) -> Thing {
    let at = vec3(hash(n), hash(n + 0.3), hash(n + 0.6));
    let size = Vec3::splat(0.2 + hash(n + 0.9) * 0.3);
    thing(size, vec3(-3.0, -0.6, -8.0) + at * vec3(6.0, 1.6, 4.0))
}

#[test]
fn a_group_grows_past_where_it_began() {
    let Some(gpu) = gpu() else { return };
    let mut scene = floor_only();
    let mut stage = stage(&gpu, &scene);
    next(&gpu, &mut stage, &mut scene);
    for round in 0..3 {
        for i in 0..20 {
            scene.props.insert(0, mote((round * 20 + i) as f32));
        }
        let after = next(&gpu, &mut stage, &mut scene);
        same(&after, &fresh(&gpu, &mut scene, Quality::HIGH));
    }
}

#[test]
fn groups_begin_empty_and_come_while_running() {
    let Some(gpu) = gpu() else { return };
    let mut scene = floor_only();
    let empty = scene.props.add(0, Layer::Solid, mesh::ball(6), Vec::new());
    let mut stage = stage(&gpu, &scene);
    let bare = next(&gpu, &mut stage, &mut scene);

    let late = scene
        .props
        .add(0, Layer::Solid, mesh::tube(0.0, 9), Vec::new());
    same(&next(&gpu, &mut stage, &mut scene), &bare);
    scene.props.insert(empty, mote(1.0));
    scene.props.insert(late, thing(BLOCK.0, BLOCK.1));
    scene
        .props
        .add(0, Layer::Solid, mesh::block(0.1), vec![mote(2.0)]);
    let after = next(&gpu, &mut stage, &mut scene);
    assert!(after != bare, "nothing came");
    same(&after, &fresh(&gpu, &mut scene, Quality::HIGH));
}

#[test]
fn a_mesh_is_swapped() {
    let Some(gpu) = gpu() else { return };
    let mut scene = floor_only();
    let size = vec3(1.2, 1.2, 1.2);
    let group = scene
        .props
        .add(0, Layer::Solid, mesh::block(0.0), Vec::new());
    let id = scene.props.insert(group, thing(size, BLOCK.1));
    let mut stage = stage(&gpu, &scene);
    let mut picker = Picker::new(&scene.props);
    let cube = next(&gpu, &mut stage, &mut scene);
    // Near a corner of the cube's front, past a ball in its place.
    let corner = BLOCK.1 + vec3(0.5, 0.5, 0.6);
    assert_eq!(picked(&picker, corner), Some(id));

    // More corners than before, then fewer.
    for mesh in [mesh::ball(12), mesh::tube(0.0, 5)] {
        scene.props.reshape(group, mesh);
        picker.follow(&scene.props);
        let after = next(&gpu, &mut stage, &mut scene);
        assert!(after != cube, "the old mesh stays");
        same(&after, &fresh(&gpu, &mut scene, Quality::HIGH));
        assert_eq!(picked(&picker, corner), None);
    }
}

#[test]
fn no_stage_and_no_rebuild_loses_a_change() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Table::new(Vec::new(), 2.0);
    let mut one = stage(&gpu, &scene);
    let mut two = stage(&gpu, &scene);
    next(&gpu, &mut one, &mut scene);
    next(&gpu, &mut two, &mut scene);

    scene.props.insert(0, mote(3.0));
    next(&gpu, &mut one, &mut scene);
    scene.props.set(block_id(), thing(BLOCK.0, ASIDE));
    one.refine(&gpu, Quality::LOW);
    scene.props.insert(0, mote(4.0));
    let coarse = next(&gpu, &mut one, &mut scene);
    same(&coarse, &fresh(&gpu, &mut scene, Quality::LOW));
    let other = next(&gpu, &mut two, &mut scene);
    same(&other, &fresh(&gpu, &mut scene, Quality::HIGH));
}

/// The meshes of the groups that `churn` changes.
fn shape(n: usize) -> mesh::Mesh {
    match n % 3 {
        0 => mesh::block(0.05),
        1 => mesh::ball(5),
        _ => mesh::tube(0.2, 7),
    }
}

/// What should be there: each group's mesh and its things, told apart by their numbers.
type Told = Vec<(usize, Vec<(Id, Thing)>)>;

/// One change picked by `n`, in the scene and in the record.
fn churn(props: &mut Props, told: &mut Told, n: f32) {
    let pick = |k: f32, of: usize| (hash(n + k) * of as f32) as usize % of;
    if told.is_empty() || pick(0.1, 20) == 0 {
        let group = props.add(0, Layer::Solid, shape(told.len()), Vec::new());
        assert_eq!(group, told.len() + 1);
        told.push((told.len(), Vec::new()));
        return;
    }
    let at = pick(0.2, told.len());
    let (mesh, things) = &mut told[at];
    let group = at + 1;
    match pick(0.3, 10) {
        0..4 => {
            let new = mote(n);
            things.push((props.insert(group, new), new));
        }
        4..6 if !things.is_empty() => {
            let (id, _) = things.remove(pick(0.4, things.len()));
            props.remove(id);
        }
        6..9 if !things.is_empty() => {
            let i = pick(0.5, things.len());
            things[i].1 = mote(n + 500.0);
            props.set(things[i].0, things[i].1);
        }
        9 => {
            *mesh += 1;
            props.reshape(group, shape(*mesh));
        }
        _ => {}
    }
}

#[test]
fn any_changes_end_like_a_scene_built_anew() {
    let Some(gpu) = gpu() else { return };
    let mut scene = floor_only();
    let mut stage = stage(&gpu, &scene);
    let mut picker = Picker::new(&scene.props);
    let mut told = Told::new();
    for step in 0..600 {
        churn(&mut scene.props, &mut told, step as f32 * 1.7);
        // Some changes pile up before anyone looks.
        if step % 37 == 0 {
            next(&gpu, &mut stage, &mut scene);
        }
        if step % 53 == 0 {
            picker.follow(&scene.props);
        }
    }
    picker.follow(&scene.props);

    let mut anew = floor_only();
    for (mesh, things) in &told {
        let things = things.iter().map(|t| t.1).collect();
        anew.props.add(0, Layer::Solid, shape(*mesh), things);
    }
    let lived = next(&gpu, &mut stage, &mut scene);
    same(&lived, &fresh(&gpu, &mut anew, Quality::HIGH));

    let built = Picker::new(&anew.props);
    let seen = |p: &Picker, at| {
        p.pick(towards(at), 0.0, |_| Role::Grab)
            .map(|h| (h.id().group(), h.at()))
    };
    for i in 0..200 {
        let (x, y) = ((i % 20) as f32 * 0.3 - 2.85, (i / 20) as f32 * 0.16 - 0.6);
        let at = vec3(x, y, -6.0);
        assert_eq!(seen(&picker, at), seen(&built, at), "ray {i}");
    }
}
