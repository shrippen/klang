//! What lives, or does not, in the ghost forest: ravens, eyes in the thickets, the shades.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec2, vec3};

use super::{KIND, height, path};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::PERIOD;

/// `home.z` of what the shader moves.
const FLYING: f32 = 2.0;
const SHADE: f32 = 3.0;

/// Body, head, beak and tail, its beak along +x.
fn body() -> Mesh {
    let mut bird = Mesh::default();
    let beak = turned(vec3(0.33, 0.14, 0.0), vec3(0.055, 0.15, 0.055), Vec3::Z * -1.75);
    let tail = turned(vec3(-0.3, -0.02, 0.0), vec3(0.3, 0.035, 0.11), Vec3::Z * 0.25);
    bird.join(&mesh::ball(6), turned(Vec3::ZERO, vec3(0.44, 0.22, 0.19), Vec3::Z * 0.35), Vec3::ONE)
        .join(&mesh::ball(5), at(vec3(0.19, 0.15, 0.0), Vec3::splat(0.14)), Vec3::ONE)
        .join(&mesh::tube(0.0, 5), beak, Vec3::splat(0.7))
        .join(&mesh::block(0.3), tail, Vec3::ONE);
    bird
}

/// A raven in the air: wings spread, their tips ragged.
fn flyer() -> Mesh {
    const SPANS: u32 = 5;
    let mut bird = body();
    for side in [-1.0, 1.0] {
        let first = bird.corners.len() as u32;
        for i in 0..=SPANS {
            let out = i as f32 / SPANS as f32;
            let front = 0.1 - 0.16 * out * out;
            // Feathers stick out at every other place.
            let ragged = if i % 2 == 1 { 0.05 } else { 0.0 };
            let back = -0.14 - 0.08 * out - ragged + 0.12 * out * out * out;
            for x in [front, back] {
                bird.corner(vec3(x, 0.03, side * out * 0.62), Vec3::Y, vec2(out, x));
            }
        }
        for i in 0..SPANS {
            let a = first + i * 2;
            bird.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            bird.order.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
        }
    }
    bird
}

pub(super) fn ravens(props: &mut Props) {
    let black = vec3(0.018, 0.02, 0.03);
    // Sitting on the ground by the path, on posts of the fence.
    let sitting = (0..30).map(|i| {
        let n = i as f32 * 4.3;
        let x = (i as f32 + hash(n)) * PERIOD / 30.0;
        let (y, z) = if i % 2 == 0 && super::in_yard(x) {
            (height(x, -11.5) + 1.6, -11.5)
        } else {
            let z = path(x) + (hash(n + 1.0) - 0.5) * 3.0;
            (height(x, z) + 0.14, z)
        };
        let way = if hash(n + 2.0) > 0.5 { 0.0 } else { PI };
        let by = turned(vec3(x, y, z), Vec3::splat(1.1), vec3(0.0, way + hash(n + 3.0) - 0.5, 0.0));
        along(KIND, by, black, [0.0, hash(n + 4.0)]).rough(0.45).look(Look::Raven)
    });
    props.add(KIND.part(), Layer::Bare, body(), sitting.collect());
    // Flocks high over the trees, before the moon's side of the sky.
    let flocks = [[20.0, 3.5, -34.0], [105.0, 5.0, -52.0], [208.0, 2.6, -29.0], [330.0, 6.0, -60.0]];
    let flying = (0..34).map(|i| {
        let n = i as f32 * 2.9;
        let [x, y, z] = flocks[i % flocks.len()];
        let place = vec3(
            x + (hash(n) - 0.5) * 16.0,
            y + (hash(n + 1.0) - 0.5) * 3.0,
            z + (hash(n + 2.0) - 0.5) * 10.0,
        );
        let by = turned(place, Vec3::splat(1.2), vec3(0.0, PI + (hash(n + 3.0) - 0.5), 0.0));
        along(KIND, by, black, [FLYING, hash(n + 4.0)]).rough(0.5).look(Look::Raven)
    });
    props.add(KIND.part(), Layer::Bare, flyer(), flying.collect());
}

/// Pairs of small lights low in the thickets.
pub(super) fn eyes(props: &mut Props) {
    let pairs = 34;
    let things = (0..pairs).flat_map(|i| {
        let n = i as f32 * 5.3;
        let x = (i as f32 + hash(n)) * PERIOD / pairs as f32;
        let z = -13.0 - hash(n + 1.0) * 24.0;
        let y = height(x, z) + 0.35 + hash(n + 2.0).powi(2) * 1.1;
        let apart = 0.09 + 0.05 * hash(n + 3.0);
        let amber = if hash(n + 4.0) > 0.35 {
            vec3(1.0, 0.55, 0.05)
        } else {
            vec3(0.55, 1.0, 0.25)
        };
        [-apart, apart].map(|side| {
            let by = at(vec3(x + side, y, z), vec3(0.12, 0.062, 0.05));
            along(KIND, by, amber, [0.0, 0.0])
                .glow(4.0)
                .seed(hash(n + 5.0))
                .look(Look::Eye)
        })
    });
    let things: Vec<Thing> = things.collect();
    props.add(KIND.part(), Layer::Bare, mesh::ball(5), things);
}

/// The card a shade is painted on by the shader.
pub(super) fn shades(props: &mut Props) {
    let mut card = Mesh::default();
    card.face([
        vec3(-1.3, 0.0, 0.0),
        vec3(1.3, 0.0, 0.0),
        vec3(1.3, 3.4, 0.0),
        vec3(-1.3, 3.4, 0.0),
    ]);
    let things = [(64.0, -14.0), (183.0, -19.0), (297.0, -13.0), (391.0, -17.0)].map(|(x, z)| {
        let by = at(vec3(x, height(x, z) + 0.1, z), Vec3::ONE);
        along(KIND, by, Vec3::ONE, [SHADE, hash(x * TAU)]).look(Look::Shade)
    });
    props.add(KIND.part(), Layer::Sheet, card, things.to_vec());
}
