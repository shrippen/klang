//! Under water (draft): the train runs through a glass tunnel along a reef. Ribs, rails and
//! glass of the tunnel, outside it the reef, kelp, schools of fish, jellyfish, a manta, a
//! whale and shafts of light from the surface.
//!
//! ```text
//!  seen along the track                     ___ surface (sky)
//!                  glass                   shafts  \ \
//!       eye o  )  ( kelp  jelly   fish        manta   whale
//!      ======  )__/    _ /\__corals__/\_______________________  floor
//! ```

use std::f32::consts::TAU;

use glam::{Affine3A, Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};

mod meshes;
mod tunnel;

use meshes::*;

pub struct Reef;

const KIND: Kind = Kind::Reef;
/// The tunnel: its axis' height and its radius.
const AXIS: f32 = 0.4;
const RADIUS: f32 = 4.7;
/// From one rib to the next, `PERIOD` over it a whole number.
const BAY: f32 = 7.0;
/// The sea floor where it is flat.
const FLOOR: f32 = -5.6;
const PIECE: f32 = 30.0;
const FARTHEST: f32 = 110.0;
const ROWS: u32 = 120;

/// What `reef_bend` does with a thing (`home.z`); a portal is `PORTAL + border`.
mod moves {
    pub const GROUND: f32 = -1.0;
    pub const STILL: f32 = 0.0;
    pub const SWAY: f32 = 1.0;
    pub const FISH: f32 = 2.0;
    pub const PORTAL: f32 = 3.0;
    pub const JELLY: f32 = 10.0;
    pub const MANTA: f32 = 11.0;
    pub const WHALE: f32 = 12.0;
    pub const TUNNEL: f32 = 13.0;
    pub const SHAFT: f32 = 14.0;
}

const CORALS: [Vec3; 7] = [
    vec3(0.62, 0.17, 0.03),
    vec3(0.60, 0.07, 0.20),
    vec3(0.24, 0.07, 0.42),
    vec3(0.66, 0.48, 0.06),
    vec3(0.04, 0.34, 0.27),
    vec3(0.52, 0.45, 0.32),
    vec3(0.45, 0.03, 0.02),
];

/// Noise that repeats with the period.
fn rugged(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::fbm(vec3(turn.cos() * radius, turn.sin() * radius, z / long))
}

/// The sea floor: flat under the tunnel, mounds and gullies outside, falling away far off.
fn height(x: f32, z: f32) -> f32 {
    let out = smoothstep(8.0, 22.0, -z);
    let mounds = (rugged(x, z, 12.0) - 0.47).max(0.0) * 15.0;
    let lumps = (rugged(x, z, 3.5) - 0.5) * 1.8;
    let deep = smoothstep(48.0, 90.0, -z) * 7.0;
    (FLOOR + (mounds + lumps) * out - deep).min(-0.8)
}

fn floor_piece(from: f32) -> Mesh {
    let wide = PIECE as u32;
    let depth = |row: u32| -3.0 - (FARTHEST - 3.0) * (row as f32 / ROWS as f32).powf(1.3);
    let mut piece = Mesh::default();
    for row in 0..=ROWS {
        let z = depth(row);
        for i in 0..=wide {
            let x = from + i as f32;
            let at = vec3(x, height(x, z), z);
            let across = height(x + 0.5, z) - height(x - 0.5, z);
            let back = height(x, z + 0.5) - height(x, z - 0.5);
            let normal = vec3(-across, 1.0, -back).normalize_or(Vec3::Y);
            piece.corner(at, normal, vec2(x, z));
        }
    }
    mesh::grid(&mut piece, 0, wide + 1, ROWS + 1);
    for corner in &mut piece.corners {
        corner.hub = vec3(from + PIECE / 2.0, 0.0, 0.0);
    }
    let first = &piece.order[..3];
    let [a, b, c] = [first[0], first[1], first[2]].map(|i| piece.corners[i as usize].at);
    if (b - a).cross(c - a).y < 0.0 {
        piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
    piece
}

fn thing(by: Affine3A, tint: Vec3, what: f32, seed: f32) -> Thing {
    along(KIND, by, tint, [what, seed])
}

fn put(props: &mut Props, layer: Layer, mesh: Mesh, things: Vec<Thing>) {
    props.add(KIND.part(), layer, mesh, things);
}

fn floor(props: &mut Props) {
    for i in 0..(PERIOD / PIECE) as u32 {
        let flat = thing(at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, moves::GROUND, 0.0)
            .rough(0.95)
            .look(Look::Seabed);
        put(
            props,
            Layer::Solid,
            floor_piece(i as f32 * PIECE),
            vec![flat],
        );
    }
}

/// Where the rocks of the reef stand: place, size.
fn mounds() -> impl Iterator<Item = (Vec3, f32, f32)> {
    (0..150).map(|i| {
        let n = i as f32 * 3.17 + 0.5;
        let x = hash(n) * PERIOD;
        let z = -7.0 - hash(n + 1.0).powf(1.5) * 40.0;
        let size = 0.9 + 3.0 * hash(n + 2.0).powi(2);
        (vec3(x, height(x, z) + size * 0.12, z), size, n)
    })
}

fn rocks(props: &mut Props) {
    for shape in 0..3 {
        let rocks = mounds().enumerate().filter(|(i, _)| i % 3 == shape);
        let things = rocks.map(|(_, (place, size, n))| {
            let by = turned(
                place,
                vec3(size * 1.5, size * 0.8, size * 1.2),
                vec3(0.0, hash(n + 3.0) * TAU, 0.0),
            );
            thing(by, vec3(0.16, 0.13, 0.11), moves::STILL, hash(n + 4.0))
                .rough(0.95)
                .look(Look::Seabed)
        });
        let things = things.collect();
        put(
            props,
            Layer::Solid,
            mesh::boulder(shape as f32 * 2.0 + 1.5, 18),
            things,
        );
    }
}

/// Corals on the mounds and on the floor between them.
fn corals(props: &mut Props) {
    let shapes = [
        (staghorn(1.0), 1.3, moves::STILL, Look::Coral),
        (staghorn(5.0), 1.6, moves::STILL, Look::Coral),
        (brain(), 0.9, moves::STILL, Look::Brain),
        (table(), 1.1, moves::STILL, Look::Coral),
        (sponge(), 1.0, moves::STILL, Look::Coral),
        (fan(), 1.0, moves::SWAY, Look::Coral),
        (anemone(), 0.9, moves::SWAY, Look::Anemone),
    ];
    let count = shapes.len();
    let rocks: Vec<_> = mounds().collect();
    for (k, (shape, size, what, look)) in shapes.into_iter().enumerate() {
        let things = (0..3200)
            .filter(|i| i % count == k)
            .map(|i| {
                let n = i as f32 * 1.73 + 4.0;
                // Two of three sit on a rock, the others on the floor between.
                let (place, on) = if i % 3 > 0 {
                    let (rock, rs, _) = rocks[(hash(n) * rocks.len() as f32) as usize % rocks.len()];
                    let off = vec3(hash(n + 1.0) - 0.5, 0.0, hash(n + 2.0) - 0.5);
                    let off = off * rs * 1.1;
                    let top = rs * 0.34 * (1.0 - (off.length() / rs).powi(2) * 0.8);
                    (rock + off + Vec3::Y * top, rs.min(2.2) * 0.35 + 0.55)
                } else {
                    let x = hash(n + 3.0) * PERIOD;
                    let z = -5.6 - hash(n + 4.0).powf(1.7) * 36.0;
                    (vec3(x, height(x, z) - 0.05, z), 0.75)
                };
                let tint = CORALS[(hash(n + 5.0) * 6.99) as usize];
                let big = size * on * (0.6 + 0.8 * hash(n + 6.0));
                let turn = vec3(
                    (hash(n + 7.0) - 0.5) * 0.5,
                    hash(n + 8.0) * TAU,
                    (hash(n + 9.0) - 0.5) * 0.5,
                );
                thing(
                    turned(place, Vec3::splat(big), turn),
                    tint,
                    what,
                    hash(n + 10.0),
                )
                .rough(0.7)
                .look(look)
            })
            .collect();
        put(props, Layer::Solid, shape, things);
    }
}

fn forest(props: &mut Props) {
    let things = (0..640).map(|i| {
        let n = i as f32 * 2.31;
        // In clumps, so there are gaps to look through.
        let clump = (i / 12) as f32 * 5.7;
        let x = hash(clump) * PERIOD + (hash(n) - 0.5) * 7.0;
        let z = -8.0 - hash(clump + 1.0).powf(1.3) * 30.0 + (hash(n + 1.0) - 0.5) * 5.0;
        let tall = 4.0 + 7.0 * hash(n + 2.0);
        let by = turned(
            vec3(x, height(x, z) - 0.1, z.min(-6.5)),
            vec3(tall * 0.8, tall, tall * 0.8),
            Vec3::Y * hash(n + 3.0) * TAU,
        );
        let tint = vec3(0.07, 0.11, 0.02).lerp(vec3(0.28, 0.2, 0.03), hash(n + 4.0));
        thing(by, tint, moves::SWAY, hash(n + 5.0))
            .rough(0.6)
            .look(Look::Frond)
    });
    let things = things.collect();
    put(props, Layer::Solid, kelp(), things);
}

/// Pebbles, shells and young growth that fill the floor.
fn rubble(props: &mut Props) {
    let things = (0..5200).map(|i| {
        let n = i as f32 * 0.977 + 11.0;
        let x = hash(n) * PERIOD;
        let z = -4.8 - hash(n + 1.0).powf(1.6) * 30.0;
        let size = 0.08 + 0.5 * hash(n + 2.0).powi(3);
        let by = turned(
            vec3(x, height(x, z) + size * 0.15, z),
            vec3(size * 1.3, size * 0.7, size),
            vec3(0.0, hash(n + 3.0) * TAU, hash(n + 4.0) - 0.5),
        );
        let tint = match (hash(n + 5.0) * 8.0) as u32 {
            0 => CORALS[(hash(n + 6.0) * 6.99) as usize] * 0.7,
            1 => vec3(0.5, 0.44, 0.34),
            _ => vec3(0.1, 0.085, 0.07),
        };
        thing(by, tint, moves::STILL, hash(n + 7.0))
            .rough(0.9)
            .look(Look::Coral)
    });
    let things = things.collect();
    put(props, Layer::Bare, mesh::boulder(7.0, 7), things);
}

/// Schools: place along the track, height, depth, fish, size of each, colour.
const SCHOOLS: [(f32, f32, f32, u32, f32, Vec3); 12] = [
    (12.0, 1.2, -9.0, 110, 0.5, vec3(0.55, 0.65, 0.72)),
    (40.0, -1.9, -7.0, 45, 0.55, vec3(0.95, 0.55, 0.03)),
    (71.0, 3.0, -17.0, 130, 0.46, vec3(0.2, 0.4, 0.75)),
    (105.0, 0.2, -7.5, 70, 0.45, vec3(0.8, 0.8, 0.2)),
    (140.0, 1.8, -10.0, 120, 0.55, vec3(0.55, 0.65, 0.72)),
    (178.0, -2.8, -12.0, 50, 0.4, vec3(0.8, 0.12, 0.05)),
    (212.0, 0.4, -20.0, 160, 0.5, vec3(0.45, 0.6, 0.66)),
    (248.0, -0.6, -7.5, 70, 0.45, vec3(0.1, 0.55, 0.55)),
    (283.0, 3.4, -14.0, 80, 0.42, vec3(0.75, 0.7, 0.55)),
    (320.0, -0.6, -8.0, 90, 0.5, vec3(0.95, 0.5, 0.04)),
    (357.0, 1.8, -24.0, 180, 0.55, vec3(0.35, 0.5, 0.7)),
    (396.0, -2.2, -11.0, 60, 0.34, vec3(0.7, 0.72, 0.8)),
];

fn schools(props: &mut Props) {
    let mut things = Vec::new();
    for (school, (x, y, z, count, size, tint)) in SCHOOLS.into_iter().enumerate() {
        for i in 0..count {
            let n = school as f32 * 17.0 + i as f32 * 0.713;
            let by = at(vec3(x, y, z), Vec3::splat(size * (0.75 + 0.5 * hash(n))));
            let seed = school as f32 + 0.999 * hash(n + 1.0);
            let tint = tint * (0.8 + 0.4 * hash(n + 2.0));
            things.push(
                thing(by, tint, moves::FISH, seed)
                    .rough(0.35)
                    .metal(0.5)
                    .look(Look::Fish),
            );
        }
    }
    put(props, Layer::Bare, fish(), things);
}

fn jellies(props: &mut Props) {
    let tints = [
        vec3(0.95, 0.25, 0.7),
        vec3(0.25, 0.75, 1.0),
        vec3(0.55, 0.35, 1.0),
        vec3(1.0, 0.55, 0.3),
    ];
    let things = (0..60).map(|i| {
        let n = i as f32 * 4.7 + 2.0;
        let x = i as f32 * PERIOD / 60.0 + (hash(n) - 0.5) * 5.0;
        let z = -6.6 - hash(n + 1.0).powi(2) * 17.0;
        let y = -2.0 + 5.0 * hash(n + 2.0);
        let size = 0.55 + 1.0 * hash(n + 3.0).powi(2);
        let by = turned(
            vec3(x, y, z),
            Vec3::splat(size),
            vec3(0.0, hash(n + 4.0) * TAU, (hash(n + 5.0) - 0.5) * 0.4),
        );
        let tint = tints[(hash(n + 6.0) * 3.99) as usize];
        thing(by, tint, moves::JELLY, hash(n + 7.0)).look(Look::Jelly)
    });
    let things = things.collect();
    put(props, Layer::Sheet, jelly(), things);
}

fn giants(props: &mut Props) {
    let mantas = [[222.0, 1.6, -14.0, 6.5], [92.0, 3.0, -19.0, 7.5], [318.0, 4.0, -24.0, 8.5]];
    let things = mantas.map(|[x, y, z, span]| {
        let by = turned(vec3(x, y, z), Vec3::splat(span), vec3(0.6, 0.25, 0.08));
        thing(by, Vec3::ONE, moves::MANTA, x * 0.01)
            .rough(0.55)
            .look(Look::Beast)
    });
    put(props, Layer::Bare, manta(), things.to_vec());
    let whales = [[120.0, 5.5, -46.0, 19.0], [345.0, 3.0, -58.0, 22.0]];
    let things = whales.map(|[x, y, z, long]| {
        let by = turned(vec3(x, y, z), Vec3::splat(long), vec3(0.0, 0.3, 0.06));
        thing(by, vec3(0.025, 0.045, 0.06), moves::WHALE, x * 0.01)
            .rough(0.7)
            .look(Look::Beast)
    });
    put(props, Layer::Bare, whale(), things.to_vec());
}

/// Shafts of light from the surface.
fn shafts(props: &mut Props) {
    let mut sheet = Mesh::default();
    for (x, y) in [(-0.5, 0.0), (0.5, 0.0), (-0.5, 1.0), (0.5, 1.0)] {
        sheet.corner(vec3(x, y, 0.0), Vec3::Z, vec2(x + 0.5, y));
    }
    sheet.order.extend([0, 1, 3, 0, 3, 2]);
    let things = (0..110).map(|i| {
        let n = i as f32 * 5.9 + 1.0;
        let x = i as f32 * PERIOD / 110.0 + (hash(n) - 0.5) * 3.0;
        let z = -9.0 - hash(n + 1.0) * 34.0;
        let wide = 0.6 + 2.6 * hash(n + 2.0).powi(2);
        let by = turned(
            vec3(x, -7.0, z),
            vec3(wide, 26.0, 1.0),
            vec3(0.0, 0.0, -0.34 + (hash(n + 3.0) - 0.5) * 0.1),
        );
        thing(by, Vec3::ONE, moves::SHAFT, hash(n + 4.0)).look(Look::Shaft)
    });
    let things = things.collect();
    put(props, Layer::Sheet, sheet, things);
}

impl World for Reef {
    fn props(&self, props: &mut Props) {
        floor(props);
        rocks(props);
        corals(props);
        rubble(props);
        forest(props);
        schools(props);
        giants(props);
        tunnel::props(props);
        shafts(props);
        jellies(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let loud = here.sound.swell;
        Mood {
            sun: vec3(0.55, 1.5, 1.55) * (0.85 + 0.45 * loud),
            way: vec3(0.34, 0.9, 0.28),
            beams: 0.012 + 0.02 * loud,
            sky: vec3(0.06, 0.28, 0.38),
            ground: vec3(0.03, 0.09, 0.1),
            fog: Fog {
                colour: vec3(0.004, 0.062, 0.098) * (0.85 + 0.4 * loud),
                density: 0.034,
                height: 400.0,
            },
            glow: vec3(0.03, 0.2, 0.26),
            spill: 0.0,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let low = here.sound.low;
        for x in here.every(0.0, BAY * 2.0, 5) {
            let much = weight(x);
            if much <= 0.0 {
                continue;
            }
            let colour = vec3(0.1, 0.75, 0.85) * much * (1.4 + 1.6 * low);
            lamps.push(Lamp::bulb(vec3(x, -1.7, -3.9), 4.5, colour));
        }
    }
}
