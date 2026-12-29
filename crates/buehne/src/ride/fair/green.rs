//! The meadow and what has grown over the fair: grass, flowers, bushes, young trees.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::{KIND, height, rugged};
use crate::light::smoothstep;
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::PERIOD;

/// `home.z`: what lies on the ground, and what the wind moves.
const GROUNDED: f32 = -1.0;
const STIRS: f32 = 5.0;
const FARTHEST: f32 = 215.0;

/// Where the trodden way of the fair runs.
fn way(x: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    -18.5 + 2.5 * (4.0 * turn).sin() + 1.5 * (11.0 * turn + 2.0).sin()
}

pub(super) fn ground(props: &mut Props) {
    const PIECE: f32 = 30.0;
    const STEP: f32 = 1.5;
    let wide = (PIECE / STEP) as u32;
    let mut deep = vec![2.0_f32];
    while *deep.last().unwrap_or(&0.0) > -FARTHEST {
        let z = *deep.last().unwrap_or(&0.0);
        deep.push(z - (1.2 + (-z).max(0.0) * 0.05));
    }
    for i in 0..(PERIOD / PIECE) as u32 {
        let from = i as f32 * PIECE;
        let mut piece = Mesh::default();
        for &z in deep.iter().rev() {
            for c in 0..=wide {
                let x = from + c as f32 * STEP;
                let across = vec3(1.4, height(x + 0.7, z) - height(x - 0.7, z), 0.0);
                let back = vec3(0.0, height(x, z - 0.7) - height(x, z + 0.7), -1.4);
                let normal = across.cross(back).normalize_or(Vec3::Y);
                piece.corner(vec3(x, height(x, z), z), normal, vec2(x, z - way(x)));
            }
        }
        mesh::grid(&mut piece, 0, wide + 1, deep.len() as u32);
        for corner in &mut piece.corners {
            corner.hub = vec3(from + PIECE / 2.0, 0.0, 0.0);
        }
        let first = [0, 1, 2].map(|i| piece.corners[piece.order[i] as usize].at);
        if (first[1] - first[0]).cross(first[2] - first[0]).y < 0.0 {
            piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
        }
        let thing = along(KIND, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUNDED, 0.0])
            .rough(0.95)
            .look(Look::Meadow);
        props.add(KIND.part(), Layer::Bare, piece, vec![thing]);
    }
}

/// Blades from one root, `tall` high.
fn tuft(blades: u32, tall: f32) -> Mesh {
    let mut tuft = Mesh::default();
    for blade in 0..blades {
        let n = blade as f32 * 3.7;
        let turn = hash(n) * TAU;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        let side = vec3(-out.z, 0.0, out.x);
        let foot = out * hash(n + 1.0) * 0.16;
        let high = tall * (0.6 + 0.6 * hash(n + 2.0));
        let bend = 0.1 + 0.35 * hash(n + 3.0);
        let first = tuft.corners.len() as u32;
        for joint in 0..=2 {
            let up = joint as f32 / 2.0;
            let place = foot + out * bend * up * up + Vec3::Y * high * up * (1.0 - 0.25 * up);
            let half = side * 0.014 * (1.0 - up * 0.9);
            let normal = (out + Vec3::Y).normalize();
            tuft.corner(place - half, normal, vec2(0.0, up));
            tuft.corner(place + half, normal, vec2(1.0, up));
        }
        for joint in 0..2 {
            let a = first + joint * 2;
            tuft.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            tuft.order.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
        }
    }
    tuft
}

/// A cloud of small leaves, one metre across.
fn foliage(leaves: u32) -> Mesh {
    let mut bush = Mesh::default();
    for i in 0..leaves {
        let n = i as f32 * 2.31;
        let turn = hash(n) * TAU;
        let up = hash(n + 1.0) * 2.0 - 1.0;
        let out = (1.0 - up * up).sqrt();
        let way = vec3(turn.cos() * out, up, turn.sin() * out);
        let place = way * (0.16 + 0.44 * hash(n + 2.0));
        let spin = glam::Quat::from_axis_angle(way, hash(n + 3.0) * TAU);
        let side = spin * way.any_orthonormal_vector() * 0.05;
        let along = way.cross(side).normalize_or_zero() * 0.13;
        let normal = (way + Vec3::Y * 0.6).normalize();
        let first = bush.corners.len() as u32;
        for (corner, uv) in [
            (place - along, vec2(0.0, 0.0)),
            (place + side, vec2(1.0, 0.5)),
            (place + along, vec2(0.0, 1.0)),
            (place - side, vec2(1.0, 0.5)),
        ] {
            bush.corner(corner, normal, uv);
        }
        bush.order.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        bush.order.extend([first, first + 2, first + 1, first, first + 3, first + 2]);
    }
    bush
}

fn grass(props: &mut Props) {
    let spot = |i: u32, salt: f32, deep: f32| {
        let n = i as f32 * 1.37 + salt;
        let x = hash(n) * PERIOD;
        let z = -4.5 - hash(n + 1.0).powf(1.7) * deep;
        let thick = rugged(x, z, 5.0);
        let trodden = (z - way(x)).abs() < 2.0;
        (thick > 0.42 && !trodden).then_some((vec3(x, height(x, z) - 0.03, z), thick, n))
    };
    let tufts = (0..5200).filter_map(|i| spot(i, 0.0, 55.0)).map(|(place, thick, n)| {
        let size = 0.55 + 0.9 * hash(n + 2.0) * smoothstep(0.42, 0.65, thick);
        let tint = vec3(0.09, 0.17, 0.05).lerp(vec3(0.34, 0.27, 0.09), hash(n + 4.0));
        let by = turned(place, Vec3::splat(size), Vec3::Y * hash(n + 3.0) * TAU);
        along(KIND, by, tint, [STIRS, hash(n + 5.0)]).look(Look::Leaf)
    });
    let tufts: Vec<Thing> = tufts.collect();
    props.add(KIND.part(), Layer::Bare, tuft(7, 0.55), tufts);

    // Flowers in patches: a stalk's tuft and its heads.
    let mut heads = Mesh::default();
    for i in 0..4 {
        let n = i as f32 * 5.1;
        let top = vec3((hash(n) - 0.5) * 0.6, 0.45 + 0.35 * hash(n + 1.0), (hash(n + 2.0) - 0.5) * 0.6);
        heads.join(&mesh::ball(3), at(top, vec3(0.09, 0.05, 0.09)), Vec3::ONE);
    }
    let flowers = (0..1400).filter_map(|i| spot(i, 511.0, 36.0)).filter_map(|(place, _, n)| {
        if rugged(place.x, place.z, 9.0) < 0.55 {
            return None;
        }
        let tint = [vec3(0.7, 0.66, 0.5), vec3(0.75, 0.45, 0.04), vec3(0.45, 0.14, 0.4)];
        let which = (rugged(place.x, place.z, 16.0) * 17.0) as usize % 3;
        let by = at(place, Vec3::splat(0.8 + 0.5 * hash(n + 2.0)));
        Some(along(KIND, by, tint[which], [STIRS, hash(n + 5.0)]).glow(0.05).look(Look::Leaf))
    });
    let flowers: Vec<Thing> = flowers.collect();
    props.add(KIND.part(), Layer::Bare, heads, flowers);
}

/// Grass, flowers, bushes, and birches that came up between the rides.
pub(super) fn growth(props: &mut Props) {
    grass(props);
    let bushes = (0..260).filter_map(|i| {
        let n = i as f32 * 2.71;
        let x = (i as f32 + hash(n)) * PERIOD / 260.0;
        let z = -8.0 - hash(n + 1.0).powf(1.3) * 75.0;
        if (z - way(x)).abs() < 3.0 || rugged(x, z, 8.0) < 0.47 {
            return None;
        }
        let size = 0.7 + 2.0 * hash(n + 2.0).powi(2);
        let by = turned(
            vec3(x, height(x, z) + size * 0.2, z),
            vec3(size * 1.2, size * 0.8, size),
            Vec3::Y * hash(n + 3.0) * TAU,
        );
        let tint = vec3(0.045, 0.1, 0.035).lerp(vec3(0.16, 0.13, 0.03), hash(n + 4.0));
        Some(along(KIND, by, tint, [0.0, hash(n + 5.0)]).look(Look::Leaf))
    });
    let bushes: Vec<Thing> = bushes.collect();
    props.add(KIND.part(), Layer::Bare, foliage(120), bushes);
    trees(props);
}

/// Far woods and a few young trees between the rides: a trunk and crowns of leaves.
fn trees(props: &mut Props) {
    let stands: Vec<(Vec3, f32, f32)> = (0..420)
        .filter_map(|i| {
            let n = i as f32 * 3.19;
            let x = (i as f32 + hash(n)) * PERIOD / 420.0;
            // Most at the far edge, some strays.
            let stray = i % 9 == 0;
            let z = if stray {
                -26.0 - hash(n + 1.0) * 60.0
            } else {
                -92.0 - hash(n + 1.0) * 100.0
            };
            let size = 1.8 + 2.6 * hash(n + 2.0);
            let keep = rugged(x, z, 11.0) > if stray { 0.55 } else { 0.4 };
            keep.then_some((vec3(x, height(x, z), z), size, n))
        })
        .collect();
    let trunks = stands.iter().map(|&(foot, size, n)| {
        let by = turned(
            foot + Vec3::Y * size * 0.6,
            vec3(size * 0.09, size * 1.4, size * 0.09),
            Vec3::Z * (hash(n + 3.0) - 0.5) * 0.14,
        );
        along(KIND, by, vec3(0.16, 0.13, 0.11), [0.0; 2]).rough(0.9)
    });
    props.add(KIND.part(), Layer::Bare, mesh::tube(0.25, 6), trunks.collect());
    let crowns = stands.iter().flat_map(|&(foot, size, n)| {
        let tint = vec3(0.04, 0.09, 0.045).lerp(vec3(0.13, 0.11, 0.03), hash(n + 4.0));
        [(0.0, 1.45, 1.35), (0.3, 1.05, 0.95)].map(|(aside, up, big): (f32, f32, f32)| {
            let place = foot + vec3(aside, up, 0.1) * size;
            let by = turned(place, Vec3::splat(size * big), Vec3::Y * n);
            along(KIND, by, tint, [0.0, hash(n + 5.0)]).look(Look::Leaf)
        })
    });
    props.add(KIND.part(), Layer::Bare, foliage(62), crowns.collect::<Vec<_>>());
}
