//! The core draws a plain scene without a window: light, shadow, glow, two eyes. Runs on
//! any Vulkan driver, the one in software included (`common::gpu`).

mod common;

use std::borrow::Cow;

use common::gpu;
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Fog, Lamp, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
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
}

impl Scene for Table {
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

    fn props(&self) -> Props {
        let thing = |size: Vec3, at: Vec3| {
            Thing::new(
                Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at),
                Vec3::splat(0.6),
            )
        };
        let mut props = Props::default();
        let floor = thing(vec3(20.0, 0.2, 20.0), vec3(0.0, -1.1, -6.0));
        let block = thing(vec3(1.0, 0.2, 1.0), vec3(0.0, 0.6, -5.0));
        props.add(0, Layer::Solid, mesh::block(0.02), vec![floor, block]);
        props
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
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: self.lamps.clone(),
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            sparks: 0,
            exposure: 1.0,
            bloom: 0.0,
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
        let mut scene = Table {
            lamps: Vec::new(),
            sun: 2.0,
        };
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
    let mut scene = Table {
        lamps: vec![spot],
        sun: 0.0,
    };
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
    let mut scene = Table {
        lamps: Vec::new(),
        sun: 2.0,
    };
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
    let mut scene = Table {
        lamps: Vec::new(),
        sun: 2.0,
    };
    let first = shoot(&gpu, &mut scene, Quality::HIGH, &[head()]);
    assert_eq!(first, shoot(&gpu, &mut scene, Quality::HIGH, &[head()]));
}
