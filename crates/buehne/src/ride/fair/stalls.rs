//! Tents, booths and the strings of bulbs.

use std::f32::consts::{FRAC_PI_4, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::rides::{BLUE, MUSTARD, RED, RUST, TEAL};
use super::{KIND, height};
use crate::light::{Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props};
use crate::ride::build::{Look, Looks, along, at, turned};
use crate::ride::world::{Here, PERIOD};

/// From one pole of the strings to the next.
pub(super) const SPAN: f32 = 10.0;
const BULBS: u32 = 14;

/// Circus tents: along the track, how far off, radius, stripes round it (0: none), lean.
const TENTS: [[f32; 5]; 10] = [
    [24.0, -38.0, 6.5, 16.0, 0.02],
    [96.0, -21.0, 3.4, 12.0, -0.07],
    [112.0, -48.0, 8.0, 20.0, 0.0],
    [180.0, -24.0, 4.2, 14.0, 0.05],
    [216.0, -68.0, 9.0, 18.0, -0.02],
    [262.0, -19.0, 2.8, 10.0, 0.11],
    [330.0, -41.0, 7.0, 16.0, -0.04],
    [384.0, -23.0, 3.8, 12.0, 0.03],
    [408.0, -60.0, 8.5, 20.0, 0.02],
    [60.0, -80.0, 7.5, 16.0, -0.03],
];
/// Booths: along the track, how far off, turned.
const BOOTHS: [[f32; 3]; 11] = [
    [14.0, -16.0, 0.25],
    [78.0, -13.5, -0.35],
    [172.0, -13.0, 0.4],
    [296.0, -14.5, -0.25],
    [42.0, -18.5, -0.15],
    [118.0, -15.5, 0.1],
    [141.0, -20.0, -0.3],
    [205.0, -15.0, 0.2],
    [240.0, -22.0, -0.1],
    [352.0, -17.0, 0.15],
    [372.0, -28.0, -0.2],
];

pub(super) fn tents(props: &mut Props) {
    let ring = |points: &[(f32, f32)]| {
        let points: Vec<Vec2> = points.iter().map(|p| vec2(p.0, p.1)).collect();
        mesh::lathe(&points, 40)
    };
    // Of radius 1: a wall that bulges a little, a roof that sags, a skirt over the seam.
    let cloth = ring(&[
        (1.0, 0.0),
        (0.97, 0.3),
        (1.0, 0.62),
        (1.08, 0.56),
        (1.07, 0.66),
        (0.62, 0.82),
        (0.28, 1.08),
        (0.02, 1.5),
    ]);
    let paints = [RED, TEAL, RED, BLUE, MUSTARD];
    let things = TENTS.into_iter().enumerate().map(|(i, [x, z, radius, stripes, lean])| {
        let by = turned(
            vec3(x, height(x, z) - 0.15, z),
            vec3(radius, radius * 0.95, radius),
            vec3(0.0, hash(x), lean),
        );
        along(KIND, by, paints[i % paints.len()], [0.0; 2])
            .rough(0.85)
            .seed(stripes)
            .look(Look::Canvas)
    });
    props.add(KIND.part(), Layer::Solid, cloth, things.collect());
    // A pole and a pennant on each.
    let mut pole = Mesh::default();
    pole.join(
        &mesh::rod(&[vec3(0.0, 1.4, 0.0), vec3(0.0, 1.9, 0.0)], 0.012, 4),
        at(Vec3::ZERO, Vec3::ONE),
        Vec3::splat(0.3),
    );
    let flag = [vec3(0.0, 1.9, 0.0), vec3(0.0, 1.72, 0.0), vec3(0.34, 1.79, 0.04), vec3(0.34, 1.81, 0.04)];
    pole.face(flag);
    pole.face([flag[1], flag[0], flag[3], flag[2]]);
    let flags = TENTS.into_iter().enumerate().map(|(i, [x, z, radius, ..])| {
        let by = at(vec3(x, height(x, z) - 0.15, z), Vec3::splat(radius * 0.95));
        along(KIND, by, paints[(i + 2) % paints.len()], [0.0; 2])
            .rough(0.8)
            .look(Look::Paint)
    });
    props.add(KIND.part(), Layer::Bare, pole, flags.collect());
}

/// A booth: counter, posts, back wall, a slanted awning, a board on top. Front to +z.
fn booth() -> [Mesh; 3] {
    let bar = mesh::block(0.04);
    let mut wood = Mesh::default();
    wood.join(&bar, at(vec3(0.0, 0.55, 0.9), vec3(3.4, 1.1, 0.16)), Vec3::ONE)
        .join(&bar, at(vec3(0.0, 1.14, 0.95), vec3(3.6, 0.09, 0.4)), Vec3::splat(0.5))
        .join(&bar, at(vec3(0.0, 1.4, -0.9), vec3(3.4, 2.8, 0.12)), Vec3::splat(0.35));
    for x in [-1.65, 1.65] {
        for z in [-0.9, 0.95] {
            wood.join(&bar, at(vec3(x, 1.4, z), vec3(0.13, 2.8, 0.13)), Vec3::ONE);
        }
    }
    // Shelves with prizes nobody won.
    for (y, count) in [(1.55, 7), (2.15, 5)] {
        wood.join(&bar, at(vec3(0.0, y, -0.72), vec3(3.2, 0.05, 0.3)), Vec3::splat(0.5));
        for i in 0..count {
            let x = (i as f32 + 0.5) / count as f32 * 3.0 - 1.5;
            let n = y * 13.0 + i as f32;
            let size = 0.18 + 0.16 * hash(n);
            let paint = [Vec3::new(1.4, 0.2, 0.2), Vec3::new(0.2, 0.9, 1.0), Vec3::new(1.5, 1.1, 0.2)][(hash(n + 1.0) * 2.99) as usize];
            wood.join(&mesh::ball(5), at(vec3(x, y + size / 2.0, -0.72), Vec3::splat(size)), paint);
            wood.join(&mesh::ball(4), at(vec3(x, y + size * 1.15, -0.72), Vec3::splat(size * 0.6)), paint);
        }
    }
    let mut awning = Mesh::default();
    awning.join(&bar, turned(vec3(0.0, 2.82, 0.35), vec3(3.8, 0.07, 2.2), Vec3::X * 0.22), Vec3::ONE);
    for i in 0..10 {
        // Scallops at its front.
        let x = -1.71 + i as f32 * 0.38;
        let drop = turned(vec3(x, 2.5, 1.43), vec3(0.27, 0.27, 0.04), Vec3::Z * FRAC_PI_4);
        awning.join(&bar, drop, Vec3::splat(if i % 2 == 0 { 1.0 } else { 1.9 }));
    }
    let mut board = Mesh::default();
    board.join(&bar, at(vec3(0.0, 3.45, 0.45), vec3(2.6, 0.75, 0.1)), Vec3::ONE);
    board.join(&mesh::ball(8), at(vec3(0.0, 3.85, 0.45), vec3(0.9, 0.7, 0.08)), Vec3::ONE);
    [wood, awning, board]
}

fn booth_foot([x, z, _]: [f32; 3]) -> Vec3 {
    vec3(x, height(x, z) - 0.1, z)
}

pub(super) fn booths(props: &mut Props) {
    let [wood, awning, board] = booth();
    let paints = [RED, TEAL, MUSTARD, BLUE];
    let stand = |shift: usize, look: Look, stripes: f32| {
        let things = BOOTHS.into_iter().enumerate().map(move |(i, place)| {
            let lean = (hash(place[0]) - 0.5) * 0.09;
            let by = turned(booth_foot(place), Vec3::ONE, vec3(0.0, place[2], lean));
            let paint = paints[(i + shift) % paints.len()];
            along(KIND, by, paint, [0.0; 2]).rough(0.7).seed(stripes).look(look)
        });
        things.collect::<Vec<_>>()
    };
    props.add(KIND.part(), Layer::Solid, wood, stand(1, Look::Paint, 0.0));
    props.add(KIND.part(), Layer::Solid, awning, stand(0, Look::Canvas, -1.0));
    props.add(KIND.part(), Layer::Solid, board, stand(2, Look::Board, 0.3));
    // Bulbs round the boards, many of them dead.
    let bulbs = BOOTHS.into_iter().enumerate().flat_map(|(b, place)| {
        let turn = glam::Quat::from_rotation_y(place[2]);
        (0..22_u32).map(move |i| {
            let (x, y) = if i < 9 {
                (-1.3 + i as f32 * 0.325, 3.86)
            } else if i < 11 {
                (1.34, 3.6 - (i - 9) as f32 * 0.3)
            } else if i < 20 {
                (1.3 - (i - 11) as f32 * 0.325, 3.05)
            } else {
                (-1.34, 3.3 + (i - 20) as f32 * 0.3)
            };
            let foot = booth_foot(place) + turn * vec3(x, y, 0.55);
            let mut thing = along(KIND, at(foot, Vec3::splat(0.11)), vec3(1.0, 0.6, 0.2), [0.0; 2])
                .glow(5.0)
                .metal(i as f32)
                .look(Look::Bulb);
            if hash((b as u32 * 31 + i) as f32) < 0.22 {
                thing = thing.glow(0.0);
            }
            thing
        })
    });
    props.add(KIND.part(), Layer::Bare, mesh::ball(4), bulbs.collect());
}

/// The poles' tops: leaning, two rows that cross.
fn top(i: i32) -> Vec3 {
    let count = (PERIOD / SPAN) as i32;
    let n = i.rem_euclid(count) as f32;
    let x = i as f32 * SPAN + (hash(n) - 0.5) * 2.0;
    let z = -11.0 - 3.5 * (n * 0.618_034).rem_euclid(1.0);
    vec3(x, height(x, z) + 3.6 + 1.2 * hash(n + 1.0), z)
}

pub(super) fn strings(props: &mut Props) {
    let count = (PERIOD / SPAN) as i32;
    let poles = (0..count).map(|i| {
        let head = top(i);
        let ground = height(head.x, head.z) - 0.3;
        let high = head.y - ground;
        let by = turned(
            vec3(head.x, ground + high / 2.0, head.z),
            vec3(0.13, high, 0.13),
            vec3(0.0, 0.0, (hash(i as f32 * 3.0) - 0.5) * 0.05),
        );
        along(KIND, by, RUST, [0.0; 2]).rough(0.7).metal(0.4).look(Look::Paint)
    });
    props.add(KIND.part(), Layer::Solid, mesh::tube(0.4, 8), poles.collect());

    let mut bulbs = Vec::new();
    let mut wires = Vec::new();
    // Where a string tore, it hangs down to the grass.
    for i in 0..count {
        let (a, b) = (top(i), top(i + 1));
        let torn = hash(i as f32 * 5.3) < 0.14;
        let at_share = |t: f32| {
            let sag = 0.9 + 0.5 * hash(i as f32);
            if !torn {
                return a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
            }
            let ground = height(a.x + (b.x - a.x) * t * 0.5, a.z) + 0.15;
            let fall = a.y + (ground - a.y) * (t * 1.6).min(1.0).powf(0.7);
            vec3(a.x + (b.x - a.x) * t * 0.5, fall, a.z + (b.z - a.z) * t)
        };
        for k in 0..8_u32 {
            let (p, q) = (at_share(k as f32 / 8.0), at_share((k + 1) as f32 / 8.0));
            let way = q - p;
            let turn = glam::Quat::from_rotation_arc(Vec3::X, way.normalize_or(Vec3::X));
            let by = glam::Affine3A::from_scale_rotation_translation(vec3(way.length(), 0.016, 0.016), turn, (p + q) / 2.0);
            wires.push(along(KIND, by, Vec3::splat(0.012), [0.0; 2]).rough(0.6));
        }
        for k in 0..BULBS {
            let number = i as u32 * BULBS + k;
            let place = at_share((k as f32 + 0.5) / BULBS as f32) - Vec3::Y * 0.11;
            let colours = [vec3(1.0, 0.55, 0.12), vec3(1.0, 0.12, 0.08), vec3(0.1, 0.75, 0.6), vec3(1.0, 0.82, 0.45)];
            let mut thing = along(KIND, at(place, vec3(0.13, 0.17, 0.13)), colours[k as usize % 4], [0.0; 2])
                .glow(6.0)
                .metal(number as f32)
                .look(Look::Bulb);
            if torn || hash(number as f32 * 1.37) < 0.1 {
                thing = thing.glow(0.0);
            }
            bulbs.push(thing);
        }
    }
    props.add(KIND.part(), Layer::Bare, mesh::block(0.0), wires);
    props.add(KIND.part(), Layer::Bare, mesh::ball(4), bulbs);
}

/// Light out of the booths.
pub(super) fn lamps(here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
    for place in BOOTHS {
        let x = here.nearest(place[0]);
        let near = 1.0 - smoothstep(18.0, 27.0, x.abs());
        // Some are dark.
        if near <= 0.0 || (hash(place[0] * TAU) < 0.3) {
            continue;
        }
        let foot = booth_foot(place);
        let lamp = Lamp::bulb(vec3(x, foot.y + 2.4, foot.z + 0.3), 6.5, kelvin(2100.0) * (7.0 * near * weight(x)));
        lamps.push(lamp.halo(0.08));
    }
}
