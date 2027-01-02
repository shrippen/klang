//! The pond the water tests look at.

use std::borrow::Cow;

use klang_buehne::air::{Air, Mist};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec2, vec3};
use klang_buehne::light::{Fog, Sun};
use klang_buehne::mesh;
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::scene::{Cloud, OWN, Scene, Setting, Swarm, Water};
use klang_buehne::sound::Sound;

// ---- the scene ----------------------------------------------------------------------------

/// What the water and the light over it are made of.
#[derive(Clone, Copy)]
pub(super) struct Stuffed {
    /// Height of the one swell, metres.
    pub(super) swell: f32,
    pub(super) ripple: f32,
    /// Strength of the pattern under water.
    pub(super) web: f32,
    pub(super) absorb: f32,
    pub(super) murk: f32,
    pub(super) sky: f32,
    /// Towards the sun, and how bright it is.
    pub(super) sun: (Vec3, f32),
}

pub(super) const STILL: Stuffed = Stuffed {
    swell: 0.0,
    ripple: 0.0,
    web: 0.0,
    absorb: 0.0,
    murk: 0.0,
    sky: 0.0,
    sun: (Vec3::Y, 0.0),
};
pub(super) const ROUGH: Stuffed = Stuffed {
    swell: 0.04,
    ripple: 0.3,
    ..STILL
};

/// Metres the air reaches, and how bright its mist is: the sky over the pond is dim.
const HAZE_REACH: f32 = 30.0;
const HAZE_WHITE: f32 = 30.0;

pub(super) struct Pond {
    pub(super) waters: Vec<Water>,
    pub(super) stuff: Stuffed,
    pub(super) props: Props,
    pub(super) clouds: Vec<Cloud>,
    pub(super) swarms: Vec<Swarm>,
    /// `Setting::dry`.
    pub(super) drained: u32,
    /// Share of the light a mist over the water takes per metre; 0: no air.
    pub(super) haze: f32,
}

pub(super) fn thing(size: Vec3, at: Vec3, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
    Thing::new(by, colour)
}

/// A wide slab with its top at `top`.
pub(super) fn floor(top: f32, colour: Vec3) -> Thing {
    thing(vec3(40.0, 0.2, 40.0), vec3(0.0, top - 0.1, -10.0), colour)
}

/// A sheet at height 0, wider than any look.
pub(super) fn sheet() -> Water {
    Water {
        at: vec3(0.0, 0.0, -20.0),
        half: vec2(200.0, 200.0),
    }
}

impl Pond {
    pub(super) fn new(things: Vec<Thing>, stuff: Stuffed) -> Self {
        let mut props = Props::default();
        props.add(0, Layer::Solid, mesh::block(0.0), things);
        Self {
            waters: vec![sheet()],
            stuff,
            props,
            clouds: Vec::new(),
            swarms: Vec::new(),
            drained: 0,
            haze: 0.0,
        }
    }

    pub(super) fn dry(things: Vec<Thing>, stuff: Stuffed) -> Self {
        Self {
            waters: Vec::new(),
            ..Self::new(things, stuff)
        }
    }
}

const CODE: &str = "
fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
fn surface(p: Point) -> Stuff {
    return Stuff(p.tint.rgb * p.paint * .6 * step(p.stuff.y, 0.), 1., 0., p.tint.rgb * p.stuff.y, p.normal);
}
fn sheet(p: Point) -> vec4f { return vec4f(0.); }
fn sky(way: vec3f) -> vec3f { return vec3f(frame.own[1].x); }
fn glance(way: vec3f) -> vec3f { return sky(way); }
fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
";

const LIQUID: &str = "
fn liquid(w: u32) -> Liquid {
    var l = Liquid();
    l.waves[0] = vec4f(1.9, .8, frame.own[0].x, 0.);
    l.waves[1] = vec4f(-1.1, 2.6, frame.own[0].x * .4, 1.);
    l.ripple = vec2f(frame.own[0].y, 0.);
    l.web = vec2f(frame.own[0].z, 1.3);
    l.absorb = vec3f(frame.own[0].w);
    l.murk = vec3f(frame.own[1].y);
    return l;
}
fn water_shows(w: u32, at: vec3f) -> f32 { return 1.; }
fn foam(w: u32, at: vec3f, deep: f32) -> f32 { return 0.; }
";

/// A soot in the clouds, and particles that stand still.
const BESIDE: &str = "
fn cloud(c: u32, at: vec3f) -> Puff { return Puff(1., vec3f(0.), vec3f(0.)); }
fn grain_born(s: u32, i: u32, birth: u32, t: Tick) -> Grain {
    return Grain(vec3f(0., .6, -3.), 0., vec3f(0.), 1e9, vec3f(0.), 0u);
}
fn grain_moved(s: u32, i: u32, g: Grain, t: Tick) -> Grain { return g; }
fn grain_look(s: u32, i: u32, g: Grain) -> Look { return Look(.1, vec3f(3.), 1., 0.); }
";

impl Scene for Pond {
    fn shader(&self) -> Cow<'static, str> {
        let mut code = CODE.to_string();
        if !self.waters.is_empty() {
            code.push_str(LIQUID);
        }
        if !self.clouds.is_empty() {
            code.push_str(BESIDE);
        }
        code.into()
    }

    fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    fn swarms(&self) -> &[Swarm] {
        &self.swarms
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn air(&self) -> f32 {
        if self.haze > 0.0 { HAZE_REACH } else { 0.0 }
    }

    fn waters(&self) -> &[Water] {
        &self.waters
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        let stuff = self.stuff;
        own[0] = Vec4::new(stuff.swell, stuff.ripple, stuff.web, stuff.absorb);
        own[1] = Vec4::new(stuff.sky, stuff.murk, 0.0, 0.0);
        Setting {
            sun: Sun {
                way: stuff.sun.0.normalize(),
                colour: Vec3::splat(stuff.sun.1),
                beams: 0.0,
                about: vec3(0.0, 0.0, -4.0),
                radius: 10.0,
            },
            sky: Vec3::splat(0.02),
            ground: Vec3::splat(0.02),
            fog: Fog {
                colour: Vec3::ZERO,
                density: 0.0,
                height: 10.0,
            },
            lamps: Vec::new(),
            own,
            hidden: 0,
            dry: self.drained,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.0,
            air: Air {
                mists: vec![Mist {
                    low: 0.2,
                    high: 1.5,
                    density: self.haze,
                    colour: Vec3::splat(HAZE_WHITE),
                    billow: 1.0,
                    ..Mist::default()
                }],
                ..Air::default()
            },
        }
    }
}
