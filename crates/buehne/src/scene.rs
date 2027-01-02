//! What a scene tells the stage. A scene is one file of things and light and one of shader
//! code; the core does not change for it.

use std::borrow::Cow;

use glam::{Vec2, Vec3, Vec4};

use crate::air::Air;
use crate::grain::Grain;
use crate::land::Land;
use crate::light::{Lamp, Sun};
use crate::props::Props;
use crate::sound::Sound;

/// Numbers for the scene's own shader code (`frame.own[i]`).
pub const OWN: usize = 32;

/// How the scene stands at this moment.
pub struct Setting {
    pub sun: Sun,
    /// Light from above and from below where nothing shines directly.
    pub sky: Vec3,
    pub ground: Vec3,
    pub lamps: Vec<Lamp>,
    pub own: [Vec4; OWN],
    /// Parts (`Group::part`) that are nowhere to be seen, one bit each.
    pub hidden: u32,
    /// Sheets of water (`Scene::waters`) that are nowhere to be seen, one bit each. With all
    /// of them gone, no picture is mirrored and no water drawn.
    pub dry: u32,
    /// Sparks, flakes, dust: how many of the scene's `spark(i)` are drawn.
    pub sparks: u32,
    /// Pictures seen close, nearest first: they are kept fine (`Stage::wanted`).
    pub close: Vec<u32>,
    /// How bright the picture is developed, 1 as it is lit.
    pub exposure: f32,
    /// How much bright things spill over, about 0..1.
    pub bloom: f32,
    /// What hangs in the air (`Scene::air`).
    pub air: Air,
}

/// Particles with a memory: they stay where the last step left them. The scene's WGSL says
/// how they live (`shaders/flock.wgsl`).
#[derive(Clone, Copy, Debug)]
pub struct Swarm {
    /// How many there are at the finest quality (`Quality::swarms`).
    pub count: u32,
    pub body: Body,
}

/// Clouds, smoke, fire or ink a scene has at most.
pub const CLOUDS: usize = 8;

/// A box of air that holds something: the scene's WGSL says how dense it is where, which
/// colour it has and what it shines itself (`cloud(c, at)`, `shaders/cloud_kit.wgsl`).
/// A layer is a box that is wide and flat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    pub at: Vec3,
    /// Metres from the middle to its faces.
    pub half: Vec3,
}

/// Waters a scene has at most.
pub const WATERS: usize = 4;

/// A level sheet of water: a sea, a river, a puddle, a still mirror. The scene's WGSL says
/// how it moves and what it is made of (`liquid(w)`, `foam(w, at, deep)`,
/// `shaders/water_kit.wgsl`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// The middle of the sheet; y is its level.
    pub at: Vec3,
    /// Metres from the middle to its edges, along x and z.
    pub half: Vec2,
}

/// What a swarm's particles are made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// Light: added up, soft where it meets a surface.
    Light,
    /// Stuff: it hides what is behind it.
    Solid,
}

pub trait Scene {
    /// WGSL with the functions `shaders/kernel.wgsl` lists: `bend`, `surface`, `sheet`,
    /// `sky`, `glance`, `spark`.
    fn shader(&self) -> Cow<'static, str>;

    /// The things, the same ones for the scene's whole life: it changes them in `step`.
    fn props(&self) -> &Props;

    /// The particles with a memory, the same for the scene's whole life. Their number in
    /// this list is `s` in the shader.
    fn swarms(&self) -> &[Swarm] {
        &[]
    }

    /// Boxes with something in the air, the same for the scene's whole life, at most
    /// `CLOUDS`. Their number in this list is `c` in the shader.
    fn clouds(&self) -> &[Cloud] {
        &[]
    }

    /// Sheets of water, the same for the scene's whole life, at most `WATERS`. Their number
    /// in this list is `w` in the shader.
    fn waters(&self) -> &[Water] {
        &[]
    }

    /// Ground and plants, the same for the scene's whole life. The shader then has `ground`,
    /// `wind` and `plant_glow` (`shaders/land.wgsl`).
    fn land(&self) -> Option<&Land> {
        None
    }

    /// Maps of how its surfaces look close up, the same for the scene's whole life. Their
    /// number in this list is the layer of `grained` in the shader.
    fn grains(&self) -> &[Grain] {
        &[]
    }

    /// Goes on by `seconds` and says how it stands.
    fn step(&mut self, seconds: f32, sound: &Sound) -> Setting;

    /// Metres about `Sun::about` within which trees still throw shadows where the sun's fine
    /// map has ended: a second, coarse map, redrawn only as its window jumps on. 0: none.
    fn far_shade(&self) -> f32 {
        0.0
    }

    /// Metres to which the air is lit by sun and lamps, with beams past ridges and through
    /// clouds, and the mists of `Setting::air`. The core lays it over all that is drawn; the
    /// shader may say what else hangs there (`breath`) and, over land, what its clouds leave
    /// of the sun (`overhead`, `shaders/airlight.wgsl`). 0: no volume, so no halos of lamps,
    /// beams or mists; the haze (`Air::haze`) stays.
    fn air(&self) -> f32 {
        0.0
    }
}
