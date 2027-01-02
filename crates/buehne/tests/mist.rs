//! The air of a scene without land: lamps light it, and mist hangs in it in layers
//! (`Setting::air`).

mod common;

use std::borrow::Cow;

use common::{gpu, riding};
use klang_buehne::air::{Air, Mist, Over};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, dvec3, vec3};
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
/// A cone lit evenly stays below this, one with dust in it above.
const STREAKED: f32 = 0.4;
/// As bright as a city's haze may be against open sky.
const SHEET: f32 = 60.0;
/// Just over a layer its billows alone differ less than this from place to place, a top that
/// rises and falls more.
const RISEN: f32 = 60.0;
/// Metres of a wisp wide enough for the top to rise as far as the layer is deep and more.
const WIDE_WISP: f32 = 6.0;
/// Metres the air reaches.
const REACH: f32 = 30.0;

/// Nothing but black: whatever is seen is the air's, and what stands in it hides it.
#[derive(Default)]
struct Dark {
    reach: f32,
    around: f32,
    lamps: Vec<Lamp>,
    air: Air,
    props: Props,
}

impl Scene for Dark {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff { return Stuff(vec3f(0.), 1., 0., vec3f(0.), p.normal); }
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

    fn air(&self) -> f32 {
        self.reach
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ZERO,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 12.0,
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
            air: self.air.clone(),
        }
    }
}

/// A spot from above that shows its cone.
fn lit() -> Dark {
    let mut spot = Lamp::spot(
        vec3(0.0, 4.0, -8.0),
        12.0,
        Vec3::splat(40.0),
        Vec3::NEG_Y,
        0.5,
    );
    spot.halo = 1.0;
    spot.shadow = true;
    Dark {
        reach: REACH,
        lamps: vec![spot],
        ..Dark::default()
    }
}

/// A torn or even layer of mist from 2 m to 4 m, lit from all around.
fn layered(ragged: f32) -> Dark {
    let mist = Mist {
        over: Over::World,
        low: 2.0,
        high: 4.0,
        density: 0.15,
        ragged,
        billow: 3.0,
        colour: Vec3::ONE,
        reach: 0.0,
    };
    Dark {
        reach: REACH,
        around: 0.6,
        air: Air {
            mists: vec![mist],
            ..Air::default()
        },
        ..Dark::default()
    }
}

fn head() -> View {
    View {
        at: vec3(0.0, 1.0, 0.0),
        turned: Quat::IDENTITY,
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

fn taken(gpu: &Gpu, scene: &mut Dark, quality: Quality, views: &[View], time: f32) -> Vec<Vec<u8>> {
    let mut stage = Stage::new(gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let sound = Ear::default().sound;
    let setting = scene.step(0.0, &sound);
    let now = Now {
        props: scene.props(),
        setting: &setting,
        sound: &sound,
        time,
    };
    still(gpu, &mut stage, views, SIZE, &now).expect("a picture")
}

fn shoot(gpu: &Gpu, scene: &mut Dark) -> Vec<u8> {
    taken(gpu, scene, Quality::HIGH, &[head()], 0.0).remove(0)
}

/// How bright the picture is where `at` of the scene is seen (mean of 5 by 5 pixels).
fn bright(picture: &[u8], view: &View, at: Vec3) -> f32 {
    let p = view.matrix().project_point3(at);
    let x = ((p.x * 0.5 + 0.5) * SIZE[0] as f32) as i32;
    let y = ((0.5 - p.y * 0.5) * SIZE[1] as f32) as i32;
    let spots = (-2..3).flat_map(|x| (-2..3).map(move |y| (x, y)));
    let sum: f32 = spots
        .map(|(dx, dy)| ((y + dy) * SIZE[0] as i32 + x + dx) as usize * 4)
        .map(|i| f32::from(picture[i + 1]))
        .sum();
    sum / 25.0
}

/// Mean difference of two pictures, in steps of a byte.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / a.len() as f32
}

#[test]
fn a_lamp_shows_its_cone_without_land_on_every_tier() {
    let Some(gpu) = gpu() else { return };
    let tiers = [Quality::HIGH, Quality::MIDDLE, Quality::LOW, Quality::PLAIN];
    for quality in tiers {
        let picture = taken(&gpu, &mut lit(), quality, &[head()], 0.0).remove(0);
        let inside = bright(&picture, &head(), vec3(0.0, 0.5, -8.0));
        let outside = bright(&picture, &head(), vec3(5.0, 0.5, -8.0));
        assert!(
            inside > outside + 8.0,
            "{quality:?}: {inside} in the cone, {outside} beside it"
        );
    }
}

#[test]
fn a_thing_in_the_cone_throws_a_dark_ray() {
    let Some(gpu) = gpu() else { return };
    let mut blocked = lit();
    let by = Affine3A::from_scale_rotation_translation(
        vec3(1.4, 0.2, 1.4),
        Quat::IDENTITY,
        vec3(0.0, 2.4, -8.0),
    );
    let things = vec![Thing::new(by, Vec3::ONE)];
    blocked
        .props
        .add(0, Layer::Solid, mesh::block(0.02), things);

    let under = vec3(0.0, 0.0, -8.0);
    let open = bright(&shoot(&gpu, &mut lit()), &head(), under);
    let shaded = bright(&shoot(&gpu, &mut blocked), &head(), under);
    assert!(
        shaded < open * 0.6,
        "{shaded} under the block, {open} without it"
    );
}

#[test]
fn a_layer_of_mist_stays_between_its_heights() {
    let Some(gpu) = gpu() else { return };
    let picture = shoot(&gpu, &mut layered(0.0));
    let within = bright(&picture, &head(), vec3(0.0, 3.0, -10.0));
    let below = bright(&picture, &head(), vec3(0.0, -2.0, -10.0));
    assert!(
        within > 20.0 && below < 3.0,
        "{within} in it, {below} below it"
    );
}

/// A layer's top is no ruled line: higher here, lower there.
#[test]
fn a_torn_layer_s_top_rises_and_falls() {
    let Some(gpu) = gpu() else { return };
    let mut scene = layered(1.0);
    scene.air.mists[0].billow = WIDE_WISP;
    let picture = shoot(&gpu, &mut scene);
    // Just over its flat top, across the picture.
    let over = (-8..=8).map(|i| bright(&picture, &head(), vec3(i as f32, 5.0, -15.0)));
    let (low, high) = over.fold((255.0f32, 0.0f32), |(l, h), v| (l.min(v), h.max(v)));
    assert!(high - low > RISEN, "{low} to {high} over the layer");
}

#[test]
fn wisps_go_with_the_wind_and_stand_without_it() {
    let Some(gpu) = gpu() else { return };
    let drifted = |metres: f64, time: f32| {
        let mut scene = layered(1.0);
        scene.air.drift = dvec3(metres, 0.0, 0.0);
        taken(&gpu, &mut scene, Quality::HIGH, &[head()], time).remove(0)
    };
    let first = drifted(0.0, 0.0);
    let stood = apart(&first, &drifted(0.0, 5.0));
    assert!(stood == 0.0, "moved by {stood} without wind");

    // A frame later the picture is nearly the same; after a while it is another.
    let next = apart(&first, &drifted(0.02, 0.016));
    let later = apart(&first, &drifted(2.0, 2.0));
    assert!(later > 1.0, "the wisps do not drift: {later}");
    assert!(next < later * 0.15, "{next} a frame on, {later} later");
}

/// As in the alps, whose picture's zero moves after the train: the wisps stay in the world.
#[test]
fn a_moved_zero_leaves_the_mist_where_it_is() {
    let Some(gpu) = gpu() else { return };
    let from = |zero: f64| {
        let mut scene = layered(1.0);
        scene.air.origin = dvec3(zero, 0.0, 0.0);
        let view = View {
            at: vec3(-(zero as f32), 1.0, 0.0),
            ..head()
        };
        taken(&gpu, &mut scene, Quality::HIGH, &[view], 0.0).remove(0)
    };
    let off = apart(&from(0.0), &from(64.0));
    assert!(off < 0.1, "moved by {off}");
}

/// Puts a value into one field of an air.
type Put = fn(&mut Air, f32);

/// A number that is none counts as 0: it must not spoil the picture.
#[test]
fn nonsense_in_a_mist_counts_as_nothing() {
    let Some(gpu) = gpu() else { return };
    let fields: [(&str, Put); 10] = [
        ("low", |a, v| a.mists[0].low = v),
        ("high", |a, v| a.mists[0].high = v),
        ("density", |a, v| a.mists[0].density = v),
        ("ragged", |a, v| a.mists[0].ragged = v),
        ("billow", |a, v| a.mists[0].billow = v),
        ("reach", |a, v| a.mists[0].reach = v),
        ("colour", |a, v| a.mists[0].colour = Vec3::splat(v)),
        ("origin", |a, v| a.origin = dvec3(f64::from(v), 0.0, 0.0)),
        ("drift", |a, v| a.drift = dvec3(f64::from(v), 0.0, 0.0)),
        ("indoors", |a, v| a.indoors = Vec4::splat(v)),
    ];
    let mut wrong = Vec::new();
    for (name, set) in fields {
        let with = |value: f32| {
            let mut scene = layered(1.0);
            set(&mut scene.air, value);
            shoot(&gpu, &mut scene)
        };
        let nothing = with(0.0);
        for value in [f32::NAN, f32::INFINITY] {
            let off = apart(&nothing, &with(value));
            if off > 0.0 {
                wrong.push(format!("{name} {value}: off by {off}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_scene_without_air_has_no_mist() {
    let Some(gpu) = gpu() else { return };
    let mut misty = layered(1.0);
    misty.reach = 0.0;
    let mut clear = layered(1.0);
    clear.reach = 0.0;
    clear.air = Air::default();
    assert!(shoot(&gpu, &mut misty) == shoot(&gpu, &mut clear));
}

#[test]
fn both_eyes_see_the_same_mist() {
    let Some(gpu) = gpu() else { return };
    let views = head().pair(0.064);
    let pictures = taken(&gpu, &mut layered(0.0), Quality::HIGH, &views, 0.0);
    let at = vec3(0.0, 3.0, -10.0);
    let (left, right) = (
        bright(&pictures[0], &views[0], at),
        bright(&pictures[1], &views[1], at),
    );
    assert!((left - right).abs() < 0.05 * left, "{left}, {right}");
}

/// Metres the wind carries the ride's mists in a second of riding.
fn carried(motion: Motion) -> f64 {
    let mut ride = riding(Kind::City, motion);
    let sound = Ear::default().sound;
    let before = ride.step(0.0, &sound).air.drift;
    let after = (0..60).map(|_| ride.step(1.0 / 60.0, &sound)).last();
    before.distance(after.expect("frames").air.drift)
}

#[test]
fn less_motion_rests_the_mist() {
    let (full, less) = (carried(Motion::Full), carried(Motion::Reduced));
    assert!(full > 0.5 && less == 0.0, "{full} m full, {less} m reduced");
}

#[test]
fn a_world_brings_its_own_mist_and_the_hole_none() {
    let sound = Ear::default().sound;
    for kind in Kind::ALL {
        let mut ride = riding(kind, Motion::Reduced);
        let mists = ride.step(0.0, &sound).air.mists;
        assert_eq!(mists.is_empty(), kind == Kind::Hole, "{kind:?}: {mists:?}");
    }
}

/// How unevenly the lamp's cone is bright along a level line through it, against its mean.
fn uneven(picture: &[u8], view: &View) -> f32 {
    let spots: Vec<f32> = (-8..=8)
        .map(|i| bright(picture, view, vec3(i as f32 * 0.12, 1.0, -8.0)))
        .collect();
    let mean = spots.iter().sum::<f32>() / spots.len() as f32;
    // Without the fall of light from the middle out: neighbours only.
    let steps = spots.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
    steps.sum::<f32>() / mean
}

#[test]
fn dust_streaks_a_lamp_s_cone() {
    let Some(gpu) = gpu() else { return };
    let streaked = uneven(&shoot(&gpu, &mut lit()), &head());
    assert!(streaked > STREAKED, "{streaked}");
}

/// Where a world ends, nothing stands behind its haze: it must not be a wall there.
#[test]
fn a_city_s_haze_is_no_sheet_on_the_horizon() {
    let Some(gpu) = gpu() else { return };
    let mut ride = riding(Kind::City, Motion::Reduced);
    let mut scene = Dark {
        reach: ride.air(),
        around: 0.6,
        air: ride.step(0.0, &Ear::default().sound).air,
        ..Dark::default()
    };
    // The eye in the train, looking level.
    let view = View {
        at: Vec3::ZERO,
        ..head()
    };
    let picture = taken(&gpu, &mut scene, Quality::HIGH, &[view], 0.0).remove(0);
    let below = bright(&picture, &view, vec3(0.0, -2.0, -100.0));
    assert!(below < SHEET, "{below} just below the horizon");
}
