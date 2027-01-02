//! The field the land tests look at.

use std::borrow::Cow;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3, vec4};
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::light::Sun;
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{OWN, Scene, Setting, Water};
use klang_buehne::sound::Sound;

/// What a scene with land adds to its shader.
const LAND: &str = "
        fn ground(s: Soil) -> Stuff {
            return Stuff(vec3f(.25, .2, .15), 1., 0., frame.own[2].rgb, s.normal);
        }
        fn wind() -> Gale {
            let w = frame.own[0];
            return Gale(vec2f(1., 0.), w.x, w.z, w.w, w.y);
        }
        fn plant_seen(k: u32, at: vec3f, seed: f32, light: vec3f) -> vec3f { return light; }
        fn plant_glow(k: u32, at: vec3f, tip: f32, seed: f32) -> vec3f {
            return frame.own[3].rgb;
        }
";

pub(super) struct Field {
    pub(super) land: Option<Land>,
    pub(super) props: Props,
    pub(super) waters: Vec<Water>,
    /// Towards the sun, and how bright it is.
    pub(super) sun: (Vec3, f32),
    /// Light from all around.
    pub(super) ambient: f32,
    pub(super) sky: Vec3,
    /// What the ground and the plants shine by themselves.
    pub(super) soil: Vec3,
    pub(super) green: Vec3,
    /// The wind: metres travelled, its clock, gusts, shiver.
    pub(super) wind: Vec4,
}

pub(super) fn everywhere(_: Spot) -> f32 {
    1.0
}

pub(super) fn plant(form: Form, apart: f32, tall: f32) -> Plant {
    Plant {
        form,
        apart,
        tall,
        reach: 120.0,
        colour: vec3(0.1, 0.35, 0.08),
        stem: vec3(0.09, 0.06, 0.04),
        grows: everywhere,
    }
}

pub(super) fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, colour)
}

impl Field {
    pub(super) fn new(land: Land) -> Self {
        Self {
            land: Some(land),
            props: Props::default(),
            waters: Vec::new(),
            sun: (Vec3::Y, 0.0),
            ambient: 0.4,
            sky: vec3(0.3, 0.45, 0.8),
            soil: Vec3::ZERO,
            green: Vec3::ZERO,
            wind: vec4(0.0, 0.0, 0.0, 0.0),
        }
    }

    pub(super) fn things(mut self, things: Vec<Thing>) -> Self {
        self.props.add(0, Layer::Solid, mesh::block(0.0), things);
        self
    }
}

impl Scene for Field {
    fn shader(&self) -> Cow<'static, str> {
        let code = "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb * .3, 1., 0., p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f { return frame.own[1].rgb; }
        fn glance(way: vec3f) -> vec3f { return sky(way); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .to_owned();
        let mut code = code;
        if self.land.is_some() {
            code += LAND;
        }
        if !self.waters.is_empty() {
            code += "fn liquid(w: u32) -> Liquid { return Liquid(); }
                     fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
                     fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }";
        }
        code.into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn land(&self) -> Option<&Land> {
        self.land.as_ref()
    }

    fn waters(&self) -> &[Water] {
        &self.waters
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        own[0] = self.wind;
        own[1] = self.sky.extend(0.0);
        own[2] = self.soil.extend(0.0);
        own[3] = self.green.extend(0.0);
        Setting {
            sun: Sun {
                way: self.sun.0,
                colour: Vec3::splat(self.sun.1),
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 30.0,
            },
            sky: Vec3::splat(self.ambient),
            ground: Vec3::splat(self.ambient * 0.5),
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
                    height: 100.0,
                },
                ..Default::default()
            },
        }
    }
}
