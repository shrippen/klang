//! Models loaded from glTF in the picture: place, colour, bones, shadows, many of them, and
//! files that are broken. The models are our own (`tools/make-models.py`).

mod common;
// For a scene with swarms; its own pictures are `swarm.rs`'s.
#[allow(dead_code)]
#[path = "../examples/swarm/scenes.rs"]
mod scenes;

use std::borrow::Cow;
use std::sync::Arc;

use common::gpu;
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Sun};
use klang_buehne::mesh::{self, hash};
use klang_buehne::model::{Model, Pose};
use klang_buehne::pick::{Picker, Ray, Role};
use klang_buehne::picture::Picture;
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting, Swarm};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];

const BOX: &[u8] = include_bytes!("models/box.glb");
const CARD: &[u8] = include_bytes!("models/card.glb");
const TUBE: &[u8] = include_bytes!("models/tube.glb");
const FIGURE: &[u8] = include_bytes!("models/figure.glb");

fn model(bytes: &[u8]) -> Arc<Model> {
    Arc::new(Model::from_glb(bytes).unwrap_or_else(|why| panic!("{why}")))
}

/// A floor at y = -1 under a high sun, and whatever is added.
struct Yard {
    props: Props,
}

fn thing(size: Vec3, at: Vec3, tint: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, tint)
}

/// A model standing at `at`, in its own colours.
fn stood(at: Vec3) -> Thing {
    thing(Vec3::ONE, at, Vec3::ONE)
}

impl Yard {
    fn new() -> Self {
        let mut props = Props::default();
        let floor = thing(
            vec3(20.0, 0.2, 20.0),
            vec3(0.0, -1.1, -6.0),
            Vec3::splat(0.6),
        );
        props.add(0, Layer::Solid, mesh::block(0.02), vec![floor]);
        Self { props }
    }

    fn put(&mut self, model: &Arc<Model>, at: Vec3) -> Id {
        let group = self
            .props
            .add_model(0, Layer::Solid, model.clone(), Vec::new());
        self.props.insert(group, stood(at))
    }
}

impl Scene for Yard {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb * p.paint, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return vec3f(0.); }
        fn glance(way: vec3f) -> vec3f { return vec3f(0.); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: vec3(0.0, 1.0, 0.25).normalize(),
                colour: Vec3::splat(2.0),
                beams: 0.0,
                about: vec3(0.0, 0.0, -5.0),
                radius: 12.0,
            },
            sky: Vec3::splat(0.15),
            ground: Vec3::splat(0.1),
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: Vec::new(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air: Default::default(),
        }
    }
}

fn head() -> View {
    View {
        at: vec3(0.0, 1.4, 0.0),
        turned: Quat::from_rotation_x(-0.28),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn stage(gpu: &Gpu, scene: &Yard, quality: Quality) -> Stage {
    Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"))
}

fn next_of(gpu: &Gpu, stage: &mut Stage, scene: &mut Yard, views: &[View]) -> Vec<Vec<u8>> {
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, stage, views, SIZE, &now).expect("a picture")
}

fn next(gpu: &Gpu, stage: &mut Stage, scene: &mut Yard) -> Vec<u8> {
    next_of(gpu, stage, scene, &[head()]).remove(0)
}

fn fresh(gpu: &Gpu, scene: &mut Yard, quality: Quality) -> Vec<u8> {
    next(gpu, &mut stage(gpu, scene, quality), scene)
}

/// The mean colour of 3 by 3 pixels where `at` of the scene is seen.
fn colour(picture: &[u8], view: &View, at: Vec3) -> Vec3 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as i32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as i32;
    let mut sum = Vec3::ZERO;
    for (dx, dy) in (-1..2).flat_map(|x| (-1..2).map(move |y| (x, y))) {
        let i = ((y + dy) * SIZE[0] as i32 + x + dx) as usize * 4;
        sum += vec3(
            picture[i].into(),
            picture[i + 1].into(),
            picture[i + 2].into(),
        );
    }
    sum / 9.0
}

fn seen(picture: &[u8], at: Vec3) -> Vec3 {
    colour(picture, &head(), at)
}

fn red(c: Vec3) -> bool {
    c.x > 60.0 && c.x > 2.5 * c.y && c.x > 2.5 * c.z
}

#[track_caller]
fn same(a: &[u8], b: &[u8]) {
    let off = a.iter().zip(b).filter(|(a, b)| a != b).count();
    assert!(a.len() == b.len() && off == 0, "{off} values differ");
}

/// Where the parent of `box.glb` puts its cube (side 1) and its lamp (side 0.5), from the
/// model's origin.
const CUBE: Vec3 = vec3(1.0, 1.0, 0.0);
const LAMP: Vec3 = vec3(-1.0, 1.0, 0.0);
const SPOT: Vec3 = vec3(0.0, -1.0, -5.0);

#[test]
fn a_model_stands_where_and_as_large_as_its_nodes_say() {
    let Some(gpu) = gpu() else { return };
    let boxes = model(BOX);
    let (low, high) = boxes.bounds();
    assert!(low.abs_diff_eq(vec3(-1.25, 0.5, -0.5), 1e-4), "{low}");
    assert!(high.abs_diff_eq(vec3(1.5, 1.5, 0.5), 1e-4), "{high}");

    let mut scene = Yard::new();
    let id = scene.put(&boxes, SPOT);
    let picture = fresh(&gpu, &mut scene, Quality::HIGH);
    let front = SPOT + CUBE + Vec3::Z * 0.5;
    for inside in [
        vec3(0.0, 0.0, 0.0),
        vec3(0.4, 0.4, 0.0),
        vec3(-0.4, -0.4, 0.0),
    ] {
        let c = seen(&picture, front + inside);
        assert!(red(c), "{inside}: {c}");
    }
    for outside in [vec3(0.7, 0.0, 0.0), vec3(-0.7, 0.0, 0.0)] {
        let c = seen(&picture, front + outside);
        assert!(!red(c), "{outside}: {c}");
    }

    let picker = Picker::new(&scene.props);
    let way = front - head().at;
    let hit = picker.pick(Ray::new(head().at, way), 0.0, |_| Role::Grab);
    let hit = hit.expect("the cube");
    assert_eq!(hit.id(), id);
    assert!(hit.at().abs_diff_eq(front, 0.02), "{}", hit.at());
}

#[test]
fn a_models_colour_and_glow_are_seen_and_its_thing_tints_them() {
    let Some(gpu) = gpu() else { return };
    let boxes = model(BOX);
    let mut scene = Yard::new();
    let id = scene.put(&boxes, SPOT);
    let lamp = SPOT + LAMP + Vec3::Z * 0.25;
    let cube = SPOT + CUBE + Vec3::Z * 0.5;
    let mut stage = stage(&gpu, &scene, Quality::HIGH);
    let picture = next(&gpu, &mut stage, &mut scene);
    let (glowing, lit) = (seen(&picture, lamp), seen(&picture, cube));
    // A bright lamp runs out towards white (AgX): green still leads by far.
    let leads = glowing.y - glowing.x.max(glowing.z);
    assert!(glowing.y > 200.0 && leads > 40.0, "lamp {glowing}");
    assert!(red(lit), "cube {lit}");

    // Blue light only through the tint: the red cube goes dark, the lamp dim.
    scene
        .props
        .set(id, thing(Vec3::ONE, SPOT, vec3(0.0, 0.05, 1.0)));
    let picture = next(&gpu, &mut stage, &mut scene);
    let (dim, dark) = (seen(&picture, lamp), seen(&picture, cube));
    assert!(dim.y < glowing.y - 50.0, "lamp {dim}");
    assert!(dark.x < 40.0, "cube {dark}");
}

/// The embedded PNG as the app would decode it.
fn decoded(bytes: &[u8]) -> Picture {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut pixels).expect("pixels");
    Picture::colour(info.width, info.height, &pixels).expect("a picture")
}

#[test]
fn a_models_picture_comes_over_the_album() {
    let Some(gpu) = gpu() else { return };
    let mut card = Model::from_glb(CARD).unwrap_or_else(|why| panic!("{why}"));
    let png = card.images()[0].clone();
    card.texture(0, 7);
    let mut scene = Yard::new();
    let at = vec3(0.0, -1.0, -4.0);
    scene.put(&Arc::new(card), at);
    let mut stage = stage(&gpu, &scene, Quality::HIGH);
    stage.picture(7, decoded(&png)).expect("room");
    let picture = next(&gpu, &mut stage, &mut scene);
    let left = seen(&picture, at + vec3(-0.5, 1.0, 0.0));
    let right = seen(&picture, at + vec3(0.5, 1.0, 0.0));
    assert!(left.z > 1.5 * left.x, "left {left}");
    assert!(right.x > 1.5 * right.z, "right {right}");
}

/// The tube stands on the floor; bent, its upper metre points to +x.
const TUBE_AT: Vec3 = vec3(-0.5, -1.0, -5.0);
/// Seconds into "bend" (2 s long) at its most.
const BENT: f32 = 1.0;

fn tube_yard(tube: &Arc<Model>) -> (Yard, Id) {
    let mut scene = Yard::new();
    let id = scene.put(tube, TUBE_AT);
    (scene, id)
}

/// On the upright tube near its top, on the bent arm, and on the floor under the arm.
const UPRIGHT: Vec3 = vec3(-0.5, 0.7, -4.85);
const ARM: Vec3 = vec3(0.1, 0.0, -4.85);
const BELOW: Vec3 = vec3(0.1, -1.0, -5.25);

fn bent(tube: &Model) -> Pose {
    Pose::at(tube.clip("bend").expect("bend"), BENT)
}

fn golden(c: Vec3) -> bool {
    c.x > 60.0 && c.x > 1.6 * c.z && c.y > 1.2 * c.z
}

fn bends(gpu: &Gpu, quality: Quality) {
    let tube = model(TUBE);
    let (mut scene, id) = tube_yard(&tube);
    let mut stage = stage(gpu, &scene, quality);
    let rest = next(gpu, &mut stage, &mut scene);
    assert!(golden(seen(&rest, UPRIGHT)), "{quality:?}: no tube");
    assert!(!golden(seen(&rest, ARM)), "{quality:?}: an arm at rest");

    scene.props.pose(id, bent(&tube));
    let now = next(gpu, &mut stage, &mut scene);
    assert!(!golden(seen(&now, UPRIGHT)), "{quality:?}: not bent");
    let arm = seen(&now, ARM);
    assert!(golden(arm), "{quality:?}: no arm, {arm}");
    let (was, is) = (seen(&rest, BELOW).y, seen(&now, BELOW).y);
    assert!(is < was * 0.85, "{quality:?}: no shadow, {was} then {is}");
    same(&now, &fresh(gpu, &mut scene, quality));
}

#[test]
fn bones_bend_the_mesh_and_its_shadow_at_every_quality() {
    let Some(gpu) = gpu() else { return };
    for quality in [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN] {
        bends(&gpu, quality);
    }
}

#[test]
fn two_eyes_see_the_bent_tube() {
    let Some(gpu) = gpu() else { return };
    let tube = model(TUBE);
    let (mut scene, id) = tube_yard(&tube);
    scene.props.pose(id, bent(&tube));
    let eyes = head().pair(0.4);
    let mut stage = stage(&gpu, &scene, Quality::MIDDLE);
    let pictures = next_of(&gpu, &mut stage, &mut scene, &eyes);
    assert_ne!(pictures[0], pictures[1]);
    for (picture, eye) in pictures.iter().zip(&eyes) {
        assert!(golden(colour(picture, eye, ARM)));
    }
}

/// Figure number `n` somewhere on the floor, and how it moves.
fn crowd(figure: &Model, n: usize) -> (Thing, Pose) {
    let at = vec3(
        (n % 40) as f32 * 0.45 - 9.0,
        -1.0,
        -5.0 - (n / 40) as f32 * 0.5,
    );
    let dance = figure.clip(["walk", "dance"][n % 2]).expect("a clip");
    (stood(at), Pose::at(dance, hash(n as f32) * 2.0))
}

#[test]
fn a_thousand_figures_come_move_and_go() {
    let Some(gpu) = gpu() else { return };
    let figure = model(FIGURE);
    let mut scene = Yard::new();
    let group = scene
        .props
        .add_model(0, Layer::Solid, figure.clone(), Vec::new());
    let mut stage = stage(&gpu, &scene, Quality::LOW);
    let empty = next(&gpu, &mut stage, &mut scene);

    let mut ids = Vec::new();
    for n in 0..1000 {
        let (thing, pose) = crowd(&figure, n);
        let id = scene.props.insert(group, thing);
        scene.props.pose(id, pose);
        ids.push(id);
    }
    let full = next(&gpu, &mut stage, &mut scene);
    assert!(full != empty, "nobody came");
    stage.sent(&gpu);
    let tally = stage.spent(&gpu).tally;
    assert!(tally.copies >= 1000, "{}", tally.copies);
    same(&full, &fresh(&gpu, &mut scene, Quality::LOW));

    // Some leave, the rest move on.
    for id in ids.iter().step_by(3) {
        scene.props.remove(*id);
    }
    for (n, id) in ids.iter().enumerate() {
        scene.props.pose(*id, crowd(&figure, n + 1).1);
    }
    let after = next(&gpu, &mut stage, &mut scene);
    assert!(after != full);
    same(&after, &fresh(&gpu, &mut scene, Quality::LOW));
}

#[test]
fn two_of_a_kind_move_apart() {
    let Some(gpu) = gpu() else { return };
    let tube = model(TUBE);
    let (mut scene, _) = tube_yard(&tube);
    let group = 1;
    let other = scene.props.insert(group, stood(TUBE_AT - Vec3::X * 1.5));
    scene.props.pose(other, bent(&tube));
    let picture = fresh(&gpu, &mut scene, Quality::HIGH);
    // The first stands, the second is bent towards where the first is.
    assert!(golden(seen(&picture, UPRIGHT)));
    assert!(golden(seen(&picture, ARM - Vec3::X * 1.5)));
}

/// Snow of the swarm examples, with a model standing in it.
struct Snowed {
    snow: scenes::Small,
    props: Props,
}

impl Scene for Snowed {
    fn shader(&self) -> Cow<'static, str> {
        self.snow.shader()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn swarms(&self) -> &[Swarm] {
        self.snow.swarms()
    }

    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting {
        self.snow.step(seconds, sound)
    }
}

/// The models' shader holds the scene's parts, a swarm's among them.
#[test]
fn a_model_stands_among_swarms() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Snowed {
        snow: scenes::Small::new(scenes::Kind::Snow),
        props: Props::default(),
    };
    let mut stage = Stage::new(&gpu, &scene, Quality::LOW).unwrap_or_else(|why| panic!("{why}"));
    let view = scenes::Kind::Snow.view(SIZE[0] as f32 / SIZE[1] as f32);
    let mut picture = |scene: &mut Snowed| {
        let sound = Ear::default().sound;
        let setting = scene.step(0.0, &sound);
        let now = Now {
            props: scene.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        still(&gpu, &mut stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0)
    };
    let without = picture(&mut scene);
    let group = scene
        .props
        .add_model(0, Layer::Solid, model(BOX), Vec::new());
    scene.props.insert(group, stood(vec3(0.0, -1.0, -6.0)));
    assert!(picture(&mut scene) != without, "no model");
}

/// A group of models with nothing in it asks nothing of the card.
#[test]
fn no_model_on_stage_costs_no_draw() {
    let Some(gpu) = gpu() else { return };
    let draws = |scene: &mut Yard| {
        let mut stage = stage(&gpu, scene, Quality::HIGH);
        next(&gpu, &mut stage, scene);
        stage.spent(&gpu).tally
    };
    let bare = draws(&mut Yard::new());
    let mut scene = Yard::new();
    scene
        .props
        .add_model(0, Layer::Solid, model(FIGURE), Vec::new());
    assert_eq!(draws(&mut scene), bare);
}

#[test]
fn a_moving_figure_is_picked_by_its_hull() {
    let figure = model(FIGURE);
    let mut scene = Yard::new();
    let at = vec3(0.0, -1.0, -4.0);
    let id = scene.put(&figure, at);
    let picker = Picker::new(&scene.props);
    let aim = |to: Vec3| {
        let ray = Ray::new(head().at, to - head().at);
        picker.pick(ray, 0.0, |_| Role::Grab).map(|h| h.id())
    };
    assert_eq!(aim(at + vec3(0.0, 1.2, 0.0)), Some(id));
    assert_ne!(aim(at + vec3(1.6, 1.2, 0.0)), Some(id));
}

#[test]
fn broken_files_are_errors() {
    assert!(Model::from_glb(&[]).is_err());
    assert!(Model::from_glb(b"glTF").is_err());
    assert!(Model::from_glb(b"not a model at all, just some text").is_err());
    for file in [BOX, CARD, TUBE, FIGURE] {
        assert!(Model::from_glb(file).is_ok());
        // Every beginning of a file, in steps.
        for long in (0..file.len()).step_by(file.len() / 300 + 1) {
            assert!(Model::from_glb(&file[..long]).is_err(), "{long} bytes");
        }
    }
}

/// Thousands of files with something wrong in them: an answer to each, never a panic.
#[test]
fn garbled_files_never_bring_it_down() {
    let numbers: [&[u8]; 6] = [b"0", b"1", b"9", b"-1", b"999999999", b"1e99"];
    for (which, file) in [BOX, TUBE, CARD].into_iter().enumerate() {
        for round in 0..1500 {
            let n = |k: usize| hash((round * 7 + k + which * 997) as f32 * 0.618);
            let mut bytes = file.to_vec();
            if round % 3 == 0 {
                swap_number(&mut bytes, n(1), numbers[(n(2) * 6.0) as usize % 6]);
            } else {
                for k in 0..1 + round % 5 {
                    let at = (n(k * 2 + 3) * bytes.len() as f32) as usize % bytes.len();
                    bytes[at] = (n(k * 2 + 4) * 256.0) as u8;
                }
            }
            let _ = Model::from_glb(&bytes);
        }
    }
}

/// Puts `with` in place of one number of the JSON, keeping the file's length.
fn swap_number(file: &mut [u8], pick: f32, with: &[u8]) {
    let long = u32::from_le_bytes([file[12], file[13], file[14], file[15]]) as usize;
    let json = &mut file[20..20 + long];
    let starts: Vec<usize> = (1..json.len())
        .filter(|&i| json[i].is_ascii_digit() && matches!(json[i - 1], b':' | b',' | b'['))
        .collect();
    let at = starts[(pick * starts.len() as f32) as usize % starts.len()];
    let digits = json[at..].iter().take_while(|b| b.is_ascii_digit()).count();
    // Longer numbers eat into what follows: that is garbled too.
    let end = (at + with.len().max(digits)).min(json.len());
    for (i, to) in json[at..end].iter_mut().enumerate() {
        *to = with.get(i).copied().unwrap_or(b' ');
    }
}
