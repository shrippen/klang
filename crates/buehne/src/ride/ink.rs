//! Ink in clear water (draft): abstract, for free jazz. Nothing is built out there; drops of
//! ink unfold in the shader, born on what is played, and gold threads pass now and then.
//! Between another world and this one the train runs past a long painted screen.
//!
//! ```text
//!  onsets, beats ─► Drops (own[DROPS..]) ─► ink.wgsl: three depths of ink, seen through
//!  border ────────► screen (SCREEN metres to each side) hides the change
//! ```

use glam::{Vec3, Vec4, vec3, vec4};

use super::build::{Look, Looks, along, at};
use super::track::STRETCHES;
use super::world::{Here, Kind, Mood, World};
use crate::light::{Fog, Lamp};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::sound::Sound;

pub struct Ink;

const KIND: Kind = Kind::Ink;
/// Drops told to the shader, from `own[DROPS_AT]` on; `DROPS` of `ink.wgsl`.
pub const DROPS: usize = 15;
pub const DROPS_AT: usize = 17;
/// The depths the drops float at, as `ink.wgsl`, and how much of the train's way each
/// seems to move.
const DEPTHS: [f32; 3] = [7.0, 11.0, 18.0];
const PARALLAX: [f32; 3] = [0.06, 0.045, 0.03];
/// Seconds a drop lives; `LIFE` of `ink.wgsl`.
const LIFE: f32 = 20.0;
/// Seconds at least between two drops, and at most without one.
const SOONEST: f32 = 0.45;
const LATEST: f32 = 1.3;
/// From this up an onset counts as struck, and below this it may strike again.
const STRUCK: f32 = 0.45;
const RESTED: f32 = 0.3;
/// The screen at a border reaches this far to each side: more than half of `SPAN`.
const SCREEN: f32 = 39.0;
const PANEL: f32 = 6.0;
const SCREEN_AT: f32 = -4.5;
/// `reef_bend`'s like: what `ink_bend` does with a thing (`home.z`), `+ border`.
const PORTAL: f32 = 3.0;

#[derive(Clone, Copy)]
struct Drop {
    x: f32,
    y: f32,
    age: f32,
    depth: u32,
    colour: u32,
    seed: f32,
}

/// The drops of ink that are in the water now.
pub struct Drops {
    drops: [Drop; DROPS],
    /// Born so far: the next one's chance, and the place it takes.
    born: u32,
    since: f32,
    armed: bool,
}

/// Where the next drop falls, by its number.
fn fallen(n: u32, age: f32) -> Drop {
    let chance = |k: f32| hash(n as f32 * 3.31 + k);
    let depth = [0, 1, 0, 2, 1][(n % 5) as usize];
    let far = DEPTHS[depth as usize];
    // Spread evenly by the golden ratio: no two beside each other.
    let across = (n as f32 * 0.618_034).fract() * 2.0 - 1.0;
    Drop {
        x: across * far * 1.1 + far * 0.3,
        y: (((n as f32 * 0.414_214 + 0.3).fract() - 0.5) * 0.9 + (chance(1.0) - 0.5) * 0.15) * far,
        age,
        depth,
        colour: (n * 2 + (chance(2.0) * 2.0) as u32) % 5,
        seed: chance(3.0),
    }
}

impl Default for Drops {
    fn default() -> Self {
        // The water has ink in it already when the train comes.
        let age = |i: usize| (DROPS - i) as f32 / DROPS as f32 * (LIFE - 2.0);
        Self {
            drops: std::array::from_fn(|i| fallen(i as u32, age(i))),
            born: DROPS as u32,
            since: 0.0,
            armed: true,
        }
    }
}

impl Drops {
    /// Goes on by `seconds`, in which the train ran `way` metres.
    pub fn step(&mut self, sound: &Sound, way: f32, seconds: f32) {
        for drop in &mut self.drops {
            drop.age += seconds;
            drop.x -= way * PARALLAX[drop.depth as usize];
        }
        self.since += seconds;

        let struck = sound.onset.into_iter().fold(0.0, f32::max);
        let played = self.armed && struck > STRUCK;
        if struck > STRUCK {
            self.armed = false;
        } else if struck < RESTED {
            self.armed = true;
        }
        // A full chorus drops more ink than a quiet verse.
        let latest = LATEST * (1.8 - sound.swell);
        if !(played && self.since > SOONEST || self.since > latest) {
            return;
        }
        let mut drop = fallen(self.born, 0.0);
        // A hit in the lows is a heavy drop, one in the highs a fine one.
        let weight = if played {
            0.5 + 0.5 * sound.onset[0] - 0.3 * sound.onset[2]
        } else {
            0.4
        };
        drop.seed = (drop.seed * 0.5 + weight.clamp(0.0, 0.99) * 0.5).clamp(0.0, 0.99);
        // The oldest makes room.
        let oldest = self.drops.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age));
        if let Some(to) = oldest {
            *to = drop;
        }
        self.born = self.born.wrapping_add(1);
        self.since = 0.0;
    }

    /// Each as x, y, age and depth + 4 × colour + its seed (below 1) × 32.
    pub fn tell(&self, own: &mut [Vec4]) {
        for (to, drop) in own.iter_mut().zip(&self.drops) {
            let code = (drop.depth + 4 * drop.colour) as f32 + drop.seed * 0.9;
            *to = vec4(drop.x, drop.y, drop.age.min(LIFE), code);
        }
    }
}

/// One panel of the screen: paper in a black frame with a post between two.
fn panel() -> Mesh {
    let mut out = Mesh::default();
    let bar = mesh::block(0.01);
    let paper = at(vec3(0.0, 0.5, -0.06), vec3(PANEL, 13.0, 0.06));
    out.join(&bar, paper, Vec3::ONE);
    let black = Vec3::splat(0.035);
    for x in [-0.5, 0.5] {
        let post = at(vec3(x * PANEL, 0.5, 0.0), vec3(0.16, 13.0, 0.1));
        out.join(&bar, post, black);
    }
    for y in [-1.95, 2.45] {
        let rail = at(vec3(0.0, y, 0.0), vec3(PANEL, 0.12, 0.08));
        out.join(&bar, rail, black);
    }
    out
}

fn screen(props: &mut Props) {
    let count = (SCREEN * 2.0 / PANEL) as u32;
    let things: Vec<Thing> = (0..STRETCHES as u32 - 1)
        .flat_map(|border| {
            (0..count).map(move |i| {
                let x = (i as f32 + 0.5) * PANEL - SCREEN;
                let by = at(vec3(x, 0.0, SCREEN_AT), Vec3::ONE);
                let seed = hash(i as f32 * 7.1 + 1.0);
                along(KIND, by, vec3(0.62, 0.55, 0.42), [PORTAL + border as f32, seed])
                    .rough(0.9)
                    .look(Look::Scroll)
            })
        })
        .collect();
    // Before all else: it throws no shadow that would be seen.
    props.add(KIND.part(), Layer::Bare, panel(), things);
}

impl World for Ink {
    fn props(&self, props: &mut Props) {
        screen(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        // Light ground for a warm song, dark for a sad one; `GROUND` of `ink.wgsl`.
        let light = crate::light::smoothstep(0.35, 0.45, here.sound.mood.valence);
        let both = |dark: Vec3, bright: Vec3| dark.lerp(bright, light);
        Mood {
            sun: both(vec3(0.3, 0.45, 0.8), vec3(0.7, 0.6, 0.48)),
            way: vec3(0.2, 0.8, 0.55),
            beams: 0.0,
            sky: both(vec3(0.04, 0.06, 0.12), vec3(0.2, 0.2, 0.22)),
            ground: both(vec3(0.02, 0.02, 0.04), vec3(0.16, 0.14, 0.11)),
            fog: Fog {
                colour: both(vec3(0.006, 0.01, 0.022), vec3(0.6, 0.57, 0.5)),
                density: 0.004,
                height: 400.0,
            },
            glow: both(vec3(0.04, 0.06, 0.14), vec3(0.09, 0.075, 0.055)),
            spill: 0.0,
        }
    }

    fn lamps(&self, _: &Here, _: &dyn Fn(f32) -> f32, _: &mut Vec<Lamp>) {
    }
}
