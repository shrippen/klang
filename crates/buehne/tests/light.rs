//! How light sits on things: contact, mirrors, and nothing that glitters as the eye moves.
//! Runs on any Vulkan driver (`common::gpu`).

mod common;

use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;

use common::develop::{decode, unmapped};
use common::{gpu, riding, shoot as ride_on};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Lamp, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::Motion;
use klang_buehne::ride::world::Kind;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [320, 240];
/// The same shape, fine: what darkens a corner reaches as far in any picture.
const FINE: [u32; 2] = [1440, 1080];
const WHOLE: [u32; 2] = [1920, 1080];
/// Pixels of `WHOLE` across a plate that has room for its neighbours.
const BROAD: f32 = 300.0;
/// Metres of the eye above the floor, and of a wall to its right.
const EYE: f32 = 1.6;
const WALL: f32 = 1.5;
/// The floor's height.
const FLOOR: f32 = -1.0;

/// A grey floor with a block resting on it, under light from all around.
struct Room {
    lamps: Vec<Lamp>,
    /// Shader code of its own before `surface`.
    more: &'static str,
    /// The body of the shader's `surface`.
    surface: &'static str,
    /// The body of its `glance`.
    glance: &'static str,
    around: f32,
    /// Its strength, and how far about the block its shadow map reaches.
    sun: f32,
    reach: f32,
    props: Props,
}

fn thing(size: Vec3, at: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, Vec3::splat(0.6))
}

const PLAIN_SURFACE: &str = "return Stuff(p.tint.rgb * p.paint, 1., 0., vec3f(0.), p.normal);";

impl Room {
    fn new() -> Self {
        let mut props = Props::default();
        let things = vec![
            thing(vec3(20.0, 0.2, 20.0), vec3(0.0, FLOOR - 0.1, -6.0)),
            thing(Vec3::ONE, vec3(0.0, FLOOR + 0.5, -5.0)),
        ];
        props.add(0, Layer::Solid, mesh::block(0.02), things);
        Self {
            lamps: Vec::new(),
            more: "",
            surface: PLAIN_SURFACE,
            glance: "return vec3f(0.);",
            around: 0.3,
            sun: 0.0,
            reach: 12.0,
            props,
        }
    }
}

impl Scene for Room {
    fn shader(&self) -> Cow<'static, str> {
        format!(
            "
            {}
            fn bend(at: vec3f, c: Corner) -> vec3f {{ return at; }}
            fn surface(p: Point) -> Stuff {{ {} }}
            fn sheet(p: Point) -> vec4f {{ return vec4f(0.); }}
            fn sky(way: vec3f) -> vec3f {{ return vec3f(0.); }}
            fn glance(way: vec3f) -> vec3f {{ {} }}
            fn spark(i: u32) -> Spark {{ return Spark(vec3f(0.), 0., vec3f(0.)); }}
            ",
            self.more, self.surface, self.glance
        )
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                // Low over the floor, as the city's moon stands.
                way: vec3(0.5, 0.42, -0.75),
                colour: Vec3::splat(self.sun),
                beams: 0.0,
                about: vec3(0.0, 0.0, -5.0),
                radius: self.reach,
            },
            sky: Vec3::splat(self.around),
            ground: Vec3::splat(self.around),
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: self.lamps.clone(),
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
        at: vec3(0.0, 0.8, 0.0),
        turned: Quat::from_rotation_x(-0.3),
        lens: Lens::even(0.8, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn shoot(gpu: &Gpu, scene: &mut Room, quality: Quality, view: View) -> Vec<u8> {
    shoot_sized(gpu, scene, quality, view, SIZE)
}

fn shoot_sized(
    gpu: &Gpu,
    scene: &mut Room,
    quality: Quality,
    view: View,
    size: [u32; 2],
) -> Vec<u8> {
    let mut stage = Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, &mut stage, &[view], size, &now)
        .expect("a picture")
        .remove(0)
}

/// How bright the picture is where `at` of the scene is seen (mean of 3 by 3 pixels).
fn bright(picture: &[u8], view: &View, at: Vec3) -> f32 {
    bright_sized(picture, view, at, SIZE)
}

fn bright_sized(picture: &[u8], view: &View, at: Vec3, size: [u32; 2]) -> f32 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * size[0] as f32) as i32;
    let y = ((0.5 - p.y * 0.5) * size[1] as f32) as i32;
    let mut sum = 0.0;
    for (dx, dy) in (-1..2).flat_map(|x| (-1..2).map(move |y| (x, y))) {
        let i = ((y + dy) * size[0] as i32 + x + dx) as usize * 4;
        sum += f32::from(picture[i + 1]);
    }
    sum / 9.0
}

#[test]
fn a_thing_that_stands_darkens_the_floor_at_its_foot() {
    let Some(gpu) = gpu() else { return };
    let tiers = [Quality::HIGH, Quality::MIDDLE];
    for (quality, size) in tiers.into_iter().flat_map(|q| [(q, SIZE), (q, FINE)]) {
        let picture = shoot_sized(&gpu, &mut Room::new(), quality, head(), size);
        // The light of the scene, not what the curve makes of it: it flattens ratios.
        let at = |x: f32, z: f32| {
            let seen = bright_sized(&picture, &head(), vec3(x, FLOOR, z), size);
            unmapped(Vec3::splat(decode(seen / 255.0))).y
        };
        // Just before the block's front, and the open floor beside it.
        let (foot, open) = (at(0.0, -4.46), at(1.8, -4.46));
        // The corners' darkening alone: without it the foot is as bright as the open floor.
        assert!(
            foot < open * 0.88,
            "{foot} at the foot, {open} in the open: {size:?} {quality:?}"
        );
        // Light from around only dims: no grey rim a step further out.
        let near = at(0.0, -3.9);
        assert!(near > open * 0.93, "{near} a step off, {open} in the open");
    }
}

/// A flat plate alone in the air, `wide` pixels of `WHOLE` across and rolled by `roll`: how
/// bright its middle is.
fn plate(gpu: &Gpu, quality: Quality, wide: f32, roll: f32) -> f32 {
    let view = View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.8, WHOLE[0] as f32 / WHOLE[1] as f32),
    };
    let middle = vec3(0.0, 0.0, -3.0);
    let metre = view.matrix().project_point3(middle + Vec3::X).x * 0.5 * WHOLE[0] as f32;
    let size = vec3(wide / metre, 1.0, 0.01);
    let turned = Quat::from_rotation_z(roll);
    let by = Affine3A::from_scale_rotation_translation(size, turned, middle);
    let mut scene = Room::new();
    scene.props = Props::default();
    let things = vec![Thing::new(by, Vec3::splat(0.6))];
    scene.props.add(0, Layer::Solid, mesh::block(0.0), things);
    let picture = shoot_sized(gpu, &mut scene, quality, view, WHOLE);
    bright_sized(&picture, &view, middle, WHOLE)
}

/// Thinner than the way to the neighbours that give its normal, a thing must not take the
/// air behind it for a corner.
#[test]
fn a_narrow_thing_does_not_darken_itself() {
    let Some(gpu) = gpu() else { return };
    let mut dark = Vec::new();
    for quality in [Quality::HIGH, Quality::MIDDLE] {
        for roll in [0.0, 0.5, FRAC_PI_2] {
            let broad = plate(&gpu, quality, BROAD, roll);
            assert!(broad > 100.0, "no light on the plate: {broad}");
            for wide in [20.0, 31.0] {
                let narrow = plate(&gpu, quality, wide, roll);
                if narrow < broad * 0.95 {
                    dark.push(format!(
                        "{wide} px, rolled {roll:.1}, scale {}: {narrow:.0} of {broad:.0}",
                        quality.scale
                    ));
                }
            }
        }
    }
    assert!(dark.is_empty(), "{dark:#?}");
}

/// On a floor seen flat the way to the neighbours grows long with the distance: it must not
/// count as air, or the darkening at a wall would end at a line.
#[test]
fn a_far_floor_is_still_dark_at_the_wall() {
    let Some(gpu) = gpu() else { return };
    let view = View {
        at: vec3(0.0, FLOOR + EYE, 0.0),
        turned: Quat::IDENTITY,
        lens: Lens::even(0.8, WHOLE[0] as f32 / WHOLE[1] as f32),
    };
    for quality in [Quality::HIGH, Quality::MIDDLE] {
        let mut scene = Room::new();
        scene.props = Props::default();
        let things = vec![
            thing(vec3(20.0, 0.2, 30.0), vec3(0.0, FLOOR - 0.1, -12.0)),
            thing(vec3(0.2, 3.0, 20.0), vec3(WALL + 0.1, FLOOR + 1.5, -13.0)),
        ];
        scene.props.add(0, Layer::Solid, mesh::block(0.0), things);
        let picture = shoot_sized(&gpu, &mut scene, quality, view, WHOLE);
        let at = |x: f32, z: f32| bright_sized(&picture, &view, vec3(x, FLOOR, z), WHOLE);
        for far in [6.0, 7.0, 8.0, 10.0] {
            let (beside, open) = (at(WALL - 0.1, -far), at(0.0, -far));
            // On NVIDIA 5 to 8 levels darker than the open floor, the grain moves it by one; with
            // every long way to a neighbour taken for air, at most 3 at 8 m or 10 m.
            assert!(
                open - beside > 4.0,
                "{beside} beside the wall, {open} in the open: {far} m {quality:?}"
            );
        }
    }
}

/// What a mesh knows of how open it lies dims every lamp and the light from around alike.
#[test]
fn a_closed_corner_gets_less_light() {
    let Some(gpu) = gpu() else { return };
    let lit = |around: f32, lamps: Vec<Lamp>, open: f32| {
        let mut scene = Room::new();
        (scene.around, scene.lamps) = (around, lamps);
        let mut floor = mesh::block(0.0);
        for corner in &mut floor.corners {
            corner.open = open;
        }
        let place = thing(vec3(20.0, 0.2, 20.0), vec3(0.0, FLOOR - 0.1, -6.0));
        scene.props = Props::default();
        scene.props.add(0, Layer::Solid, floor, vec![place]);
        let picture = shoot(&gpu, &mut scene, Quality::PLAIN, head());
        bright(&picture, &head(), vec3(0.0, FLOOR, -4.0))
    };
    let lamp = || vec![Lamp::bulb(vec3(0.0, 1.0, -4.0), 8.0, Vec3::splat(4.0))];
    for (name, around, lamps) in [("around", 0.3, vec![]), ("a lamp", 0.0, lamp())] {
        let (free, closed) = (lit(around, lamps.clone(), 1.0), lit(around, lamps, 0.3));
        assert!(free > 20.0, "no light from {name}: {free}");
        assert!(
            closed < free * 0.75,
            "{name}: {free} in the open, {closed} closed"
        );
    }
}

/// Mean change a pixel sees as the eye turns by quarters of a pixel.
fn glitter(mut picture: impl FnMut(f32) -> Vec<u8>) -> f32 {
    let steps: Vec<_> = (0..4).map(|i| picture(i as f32 * 0.25)).collect();
    let change = |pair: &[Vec<u8>]| -> u64 {
        let both = pair[0].iter().zip(&pair[1]);
        both.map(|(a, b)| u64::from(a.abs_diff(*b))).sum()
    };
    let all: u64 = steps.windows(2).map(change).sum();
    all as f32 / (3 * steps[0].len()) as f32
}

/// `view` turned by `pixels` of a picture `wide`.
fn turned(view: View, pixels: f32, wide: u32) -> View {
    let pixel = (view.lens.right - view.lens.left) / wide as f32;
    View {
        turned: view.turned * Quat::from_rotation_y(pixels * pixel),
        ..view
    }
}

#[test]
fn bumps_finer_than_a_pixel_do_not_glitter() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Room::new();
    // Polished metal, rippled far below a pixel's size.
    scene.surface = "
        let q = p.at * 190.;
        let n = normalize(p.normal + .35 * vec3f(sin(q.x + q.z * .7), sin(q.y), sin(q.z - q.x * .4)));
        return Stuff(vec3f(.8), .2, 1., vec3f(0.), n);";
    scene.around = 0.02;
    scene.lamps = vec![Lamp::bulb(vec3(0.0, 1.0, -8.0), 20.0, Vec3::splat(30.0))];
    let mut stage = Stage::new(&gpu, &scene, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);

    let changed = glitter(|by| {
        let now = Now {
            props: scene.props(),
            setting: &setting,
            sound: &sound,
            time: 0.0,
        };
        let view = turned(head(), by, SIZE[0]);
        still(&gpu, &mut stage, &[view], SIZE, &now)
            .expect("a picture")
            .remove(0)
    });
    assert!(changed < 4.0, "{changed} of 255 a pixel");
}

/// The city's thin neon lines, far off.
#[test]
fn the_neon_holds_still_under_a_moving_eye() {
    let Some(gpu) = gpu() else { return };
    let size = [480, 200];
    let mut ride = riding(Kind::City, Motion::Full);
    let mut stage = Stage::new(&gpu, &ride, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    for frame in 0..600 {
        common::pound(&mut ear, frame as f32 * common::FRAME);
        ride.step(common::FRAME, &ear.sound);
    }
    // The same moment each time, looked at a little further aside.
    ride_on(&gpu, &mut stage, &mut ride, &ear.sound, size);
    let setting = ride.step(0.0, &ear.sound);
    let changed = glitter(|by| {
        let now = Now {
            props: ride.props(),
            setting: &setting,
            sound: &ear.sound,
            time: ride.time(),
        };
        let view = turned(ride.view(2.4), by, size[0]);
        still(&gpu, &mut stage, &[view], size, &now)
            .expect("a picture")
            .remove(0)
    });
    assert!(changed < 3.2, "{changed} of 255 a pixel");
}

/// The sizes of the patches of set pixels that hang together, in a picture of `SIZE`.
fn patches(set: &[bool]) -> Vec<usize> {
    let wide = SIZE[0] as usize;
    let mut seen = vec![false; set.len()];
    let mut sizes = Vec::new();
    for start in 0..set.len() {
        if !set[start] || seen[start] {
            continue;
        }
        let (mut open, mut size) = (vec![start], 0);
        seen[start] = true;
        while let Some(at) = open.pop() {
            size += 1;
            let left = (at % wide > 0).then(|| at - 1);
            let right = (at % wide + 1 < wide).then(|| at + 1);
            let around = [left, right, at.checked_sub(wide), Some(at + wide)];
            for next in around.into_iter().flatten() {
                if next < set.len() && set[next] && !seen[next] {
                    seen[next] = true;
                    open.push(next);
                }
            }
        }
        sizes.push(size);
    }
    sizes
}

/// A wall of rock `far` metres off with its gold shining white, and a view of it.
fn ore_wall(far: f32, filter: f32) -> (Room, View) {
    let mut scene = Room::new();
    // Where the ride writes these from Rust, this wall of its own picks them.
    scene.more = concat!(
        "const WAY = 2100.0;\nconst TURN = 3360.0;\n",
        include_str!("../shaders/round.wgsl"),
        include_str!("../shaders/ore.wgsl")
    );
    scene.surface = "
        let gold = ore_at(p.at * 1.3, 1.3 * pixel(p.at) * p.tint.x).gold;
        return Stuff(vec3f(0.), 1., 0., vec3f(gold * 4.), p.normal);";
    scene.props = Props::default();
    // The wall's paint carries how wide a pixel is taken: 0 shows the pattern itself.
    let size = Affine3A::from_scale_rotation_translation(
        vec3(60.0, 40.0, 0.2),
        Quat::IDENTITY,
        vec3(0.0, 0.0, -far),
    );
    let wall = vec![Thing::new(size, vec3(filter, 0.0, 0.0))];
    scene.props.add(0, Layer::Solid, mesh::block(0.02), wall);
    scene.around = 0.0;
    let view = View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    };
    (scene, view)
}

#[test]
fn far_ore_does_not_glitter() {
    let Some(gpu) = gpu() else { return };
    let (mut scene, view) = ore_wall(25.0, 1.0);
    let changed = glitter(|by| shoot(&gpu, &mut scene, Quality::HIGH, turned(view, by, SIZE[0])));
    assert!(changed < 0.75, "{changed} of 255 a pixel");
}

#[test]
fn the_ore_is_broken_into_pieces_not_drawn_as_strings() {
    let Some(gpu) = gpu() else { return };
    let (mut scene, view) = ore_wall(9.0, 0.0);
    let picture = shoot(&gpu, &mut scene, Quality::HIGH, view);
    let gold: Vec<bool> = picture.chunks(4).map(|p| p[1] > 110).collect();

    let sizes = patches(&gold);
    let all: usize = sizes.iter().sum();
    let largest = sizes.iter().max().copied().unwrap_or(0);
    assert!(all > 200, "no ore: {all} pixels");
    assert!(
        sizes.len() > 25 && largest * 6 < all,
        "{} pieces, the largest {largest} of {all} pixels",
        sizes.len()
    );
}

#[test]
fn a_roof_at_a_drop_is_lit_softly_not_edged() {
    let Some(gpu) = gpu() else { return };
    let mut scene = Room::new();
    // A wall whose roof is at y = 2, lit as the city's houses are.
    scene.more = include_str!("../shaders/roof.wgsl");
    scene.surface = "
        let under = 2. - p.at.y;
        let lit = select(0., crown(under, p.at.x) * .5, under > 0.);
        return Stuff(vec3f(0.), 1., 0., vec3f(lit), p.normal);";
    scene.props = Props::default();
    let wall = vec![thing(vec3(20.0, 8.0, 0.2), vec3(0.0, -2.0, -10.0))];
    scene.props.add(0, Layer::Solid, mesh::block(0.02), wall);
    scene.around = 0.0;
    let view = View {
        at: Vec3::ZERO,
        turned: Quat::IDENTITY,
        lens: Lens::even(0.6, SIZE[0] as f32 / SIZE[1] as f32),
    };
    let picture = shoot(&gpu, &mut scene, Quality::HIGH, view);

    // Down the wall from its edge, a fixture's place and between two.
    for x in [0.0, 1.6] {
        let down: Vec<f32> = (0..60)
            .map(|i| bright(&picture, &view, vec3(x, 1.95 - i as f32 * 0.05, -9.9)))
            .collect();
        let most = down.iter().copied().fold(0.0, f32::max);
        assert!(most > 30.0, "hardly lit: {most}");
        assert!(
            down[0] < most * 0.6,
            "a hard ledge: {} at the edge, {most} at most",
            down[0]
        );
        let steepest = down
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        assert!(steepest < most * 0.2, "a step of {steepest} in {most}");
    }
}

/// The floor under a low sun is as bright inside the sun's shadow map as beyond it.
#[test]
fn an_open_floor_does_not_shade_itself() {
    let Some(gpu) = gpu() else { return };
    let view = View {
        at: vec3(0.0, 5.0, 4.0),
        turned: Quat::from_rotation_x(-0.6),
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    };
    for quality in [Quality::HIGH, Quality::LOW, Quality::PLAIN] {
        let mut scene = Room::new();
        (scene.around, scene.sun, scene.reach) = (0.02, 1.0, 40.0);
        let near = shoot(&gpu, &mut scene, quality, view);
        // A map too small to reach the point looked at.
        scene.reach = 0.5;
        let free = shoot(&gpu, &mut scene, quality, view);
        for at in [
            vec3(-4.0, FLOOR, -4.0),
            vec3(-3.0, FLOOR, -8.0),
            vec3(3.0, FLOOR, -2.0),
        ] {
            let (a, b) = (bright(&near, &view, at), bright(&free, &view, at));
            assert!(
                (a - b).abs() < 3.0,
                "{a} inside, {b} without the map: {quality:?}"
            );
        }
    }
}

/// Distances are stored in steps; they must not show as rings on an open floor.
#[test]
fn an_open_dark_floor_has_no_rings() {
    let Some(gpu) = gpu() else { return };
    let view = View {
        at: vec3(0.0, 1.0, 0.0),
        turned: Quat::from_rotation_x(-0.25),
        lens: Lens::even(0.9, SIZE[0] as f32 / SIZE[1] as f32),
    };
    let floor = |quality| {
        let mut scene = Room::new();
        scene.props = Props::default();
        let ground = thing(vec3(80.0, 0.2, 80.0), vec3(0.0, FLOOR - 0.1, -30.0));
        scene
            .props
            .add(0, Layer::Solid, mesh::block(0.02), vec![ground]);
        scene.around = 0.04;
        shoot(&gpu, &mut scene, quality, view)
    };
    let picture = floor(Quality::HIGH);
    // The mean of each row's middle, where the floor is: smooth from one to the next.
    let rows: Vec<f32> = (130..235)
        .map(|y| {
            let row = (60..260).map(|x| picture[(y * SIZE[0] as usize + x) * 4] as f32);
            row.sum::<f32>() / 200.0
        })
        .collect();
    let worst = rows
        .windows(5)
        .map(|w| ((w[0] + w[4]) / 2.0 - w[2]).abs())
        .fold(0.0, f32::max);
    assert!(worst < 0.6, "bands of {worst} of 255");
}
