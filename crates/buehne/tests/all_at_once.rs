//! A scene with everything a scene can have: the files its shader is put together from must
//! not name two things alike.

mod common;

use std::borrow::Cow;

use common::gpu;
use klang_buehne::air::{Air, Haze, Mist, Over};
use klang_buehne::glam::{Affine3A, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::grain::Grain;
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::light::{Lamp, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Body, Cloud, OWN, Scene, Setting, Swarm, Water};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};

const SIZE: [u32; 2] = [160, 120];

const CODE: &str = "
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff { return Stuff(p.tint.rgb * .3, 1., 0., vec3f(0.), p.normal); }
fn sheet(p: Point) -> vec4f { return vec4f(.1, .1, .1, .5); }
fn sky(way: vec3f) -> vec3f { return vec3f(.2); }
fn glance(way: vec3f) -> vec3f { return sky(way); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0., 1., -4.), .05, vec3f(1.)); }

fn ground(s: Soil) -> Stuff { return Stuff(vec3f(.2), 1., 0., vec3f(0.), s.normal); }
fn wind() -> Gale { return Gale(vec2f(1., 0.), 0., 0., 0., 0.); }
fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f { return vec3f(0.); }

fn liquid(w: u32) -> Liquid { return Liquid(); }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }

fn cloud(c: u32, at: vec3f) -> Puff { return Puff(.2, vec3f(.5), vec3f(0.)); }

fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    return Grain(vec3f(0., 1., -4.), 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain {
    var o = g;
    o.vel = swirl(g.at, t.time);
    return o;
}
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.1, vec3f(1.), 1., 0.); }
";

struct All {
    land: Land,
    props: Props,
    waters: [Water; 1],
    clouds: [Cloud; 1],
    swarms: [Swarm; 2],
    grains: [Grain; 1],
}

fn flat(_: Vec2) -> f32 {
    0.0
}

fn speckled(at: Vec2) -> [f32; 2] {
    [at.x, at.y]
}

fn everywhere(_: Spot) -> f32 {
    1.0
}

fn plants() -> Vec<Plant> {
    vec![Plant {
        form: Form::Grass,
        apart: 1.0,
        tall: 0.3,
        reach: 30.0,
        colour: vec3(0.1, 0.3, 0.1),
        stem: Vec3::ZERO,
        grows: everywhere,
    }]
}

impl All {
    fn new(land: Land) -> Self {
        let mut props = Props::default();
        let block = |at: Vec3| {
            let by = Affine3A::from_scale_rotation_translation(Vec3::ONE, Quat::IDENTITY, at);
            vec![Thing::new(by, Vec3::ONE)]
        };
        let solid = props.add(
            0,
            Layer::Solid,
            mesh::block(0.0),
            block(vec3(-1.0, 1.0, -5.0)),
        );
        props.sift(solid);
        props.add(
            0,
            Layer::Sheet,
            mesh::block(0.0),
            block(vec3(1.0, 1.0, -5.0)),
        );
        let swarm = |body| Swarm { count: 16, body };
        Self {
            land,
            props,
            waters: [Water {
                at: vec3(0.0, 0.2, -10.0),
                half: vec2(3.0, 3.0),
            }],
            clouds: [Cloud {
                at: vec3(0.0, 3.0, -8.0),
                half: Vec3::ONE,
            }],
            swarms: [swarm(Body::Solid), swarm(Body::Light)],
            grains: [Grain {
                pattern: speckled,
                deep: 0.1,
            }],
        }
    }
}

impl Scene for All {
    fn shader(&self) -> Cow<'static, str> {
        CODE.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn land(&self) -> Option<&Land> {
        Some(&self.land)
    }

    fn waters(&self) -> &[Water] {
        &self.waters
    }

    fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn grains(&self) -> &[Grain] {
        &self.grains
    }

    fn air(&self) -> f32 {
        40.0
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        Setting {
            sun: Sun {
                way: Vec3::Y,
                colour: Vec3::ONE,
                beams: 0.1,
                about: Vec3::ZERO,
                radius: 10.0,
            },
            sky: Vec3::splat(0.2),
            ground: Vec3::splat(0.1),
            lamps: vec![Lamp::bulb(vec3(0.0, 2.0, -5.0), 6.0, Vec3::ONE).halo(0.3)],
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 8,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.2,
            air: Air {
                haze: Haze {
                    colour: Vec3::splat(0.2),
                    density: 0.02,
                    height: 20.0,
                },
                mists: vec![Mist {
                    over: Over::Ground,
                    low: 0.0,
                    high: 2.0,
                    density: 0.05,
                    ragged: 0.5,
                    billow: 3.0,
                    colour: Vec3::ONE,
                    reach: 0.0,
                }],
                ..Air::default()
            },
        }
    }
}

#[test]
fn a_scene_with_everything_is_built_and_drawn() {
    let Some(gpu) = gpu() else { return };
    let view = View {
        at: vec3(0.0, 1.5, 0.0),
        turned: Quat::IDENTITY,
        lens: Lens::even(1.0, SIZE[0] as f32 / SIZE[1] as f32),
    };
    let lands = [
        Land::new(32.0, 1.0, flat, plants()),
        Land::roaming(1.0, 2000.0, flat, plants()),
    ];
    for land in lands {
        let mut scene = All::new(land);
        for quality in [Quality::HIGH, Quality::PLAIN] {
            let mut stage = Stage::new(&gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
            let sound = Ear::default().sound;
            let setting = scene.step(0.0, &sound);
            let now = Now {
                props: &scene.props,
                setting: &setting,
                sound: &sound,
                time: 0.0,
            };
            still(&gpu, &mut stage, &[view], SIZE, &now).expect("a picture");
        }
    }
}
