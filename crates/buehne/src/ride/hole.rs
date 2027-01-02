//! Black hole: a disc of glowing gas around it, bent by its weight (all in `hole.wgsl`), and
//! boulders that drift by in its light.

use glam::{Vec3, vec3};

use super::build::{Look, Looks, along, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::air::Haze;
use crate::light::Lamp;
use crate::mesh::{self, hash};
use crate::props::{Layer, Props};

pub struct Hole;

const KIND: Kind = Kind::Hole;
const SHAPES: usize = 4;
const BOULDERS: usize = 460;

/// Where it is, seen from the train: it stands far off and drifts by slowly.
pub fn place(at: f64) -> Vec3 {
    let turn = (at / 2600.0 * std::f64::consts::TAU).sin() as f32;
    vec3(4.0 + 13.0 * turn, 4.6, -46.0)
}

impl World for Hole {
    fn props(&self, props: &mut Props) {
        for shape in 0..SHAPES {
            let mesh = mesh::boulder(shape as f32 + 1.0, 14);
            let own = (0..BOULDERS).filter(|i| i % SHAPES == shape);
            let drifting = own.map(|i| {
                let n = i as f32;
                let far = hash(n * 3.0).powi(2) * 96.0;
                let z = -7.5 - far;
                let size = (0.4 + hash(n * 5.0).powi(4) * 7.0 * (far / 24.0).min(1.0))
                    * (1.0 + far * 0.018);
                let high = (hash(n * 11.0) - 0.5) * (13.0 + far * 0.85) + 0.5;
                let shape = vec3(size, size * (0.6 + 0.4 * hash(n * 2.0)), size * 0.85);
                let turn = vec3(hash(n) * 6.0, hash(n * 7.0) * 6.0, 0.0);
                let by = turned(vec3(hash(n * 13.0) * PERIOD, high, z), shape, turn);
                along(KIND, by, vec3(0.17, 0.145, 0.125), [3.0, 0.0])
                    .rough(0.85)
                    .look(Look::Boulder)
                    .seed(hash(n * 17.0))
            });
            props.add(KIND.part(), Layer::Solid, mesh, drifting.collect());
        }
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        Mood {
            sun: vec3(2.6, 1.25, 0.5) * (0.9 + 0.2 * low),
            // The disc's light, taken from farther to the side: boulders get a lit and a
            // dark face.
            way: place(here.at) + vec3(-55.0, 14.0, 30.0),
            beams: 0.006,
            // The nebula's violet around: the boulders' dark faces keep their shape.
            sky: vec3(0.02, 0.018, 0.062),
            ground: vec3(0.013, 0.007, 0.033),
            haze: Haze {
                colour: vec3(0.0006, 0.0005, 0.0018),
                density: 0.003,
                height: 200.0,
            },
            glow: vec3(0.18, 0.05, 0.14) * (0.7 + 0.4 * low),
            spill: 0.0,
        }
    }

    fn lamps(&self, _: &Here, _: &dyn Fn(f32) -> f32, _: &mut Vec<Lamp>) {}
}
