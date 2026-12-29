//! Neon grid (draft): a dark glossy plane ruled with light, wire mountains, columns that
//! stand for bands of the sound, gates to look through, a sun of layers.
//!
//! ```text
//!   seen along the track
//!        eye o
//!       -----\                                    far range  /\/\      (z -230)
//!             \      columns A  gate  B    C     near range /\
//!   floor ~~~~~~~~~~~~|~~~~~~~~~O~~~~~|~~~~|~~~~~~~~~~~~~~~/__\~~~~~~   (FLOOR)
//! ```
//!
//! What the floor mirrors (`neon.wgsl`) is worked out from the same numbers as stands here:
//! `ridge`, the rows of columns and the gates.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::shape;

pub struct Neon;

const KIND: Kind = Kind::Neon;
/// The plane below the train.
pub const FLOOR: f32 = -7.3;
/// Rows of columns: how far off, from one to the next, where the first stands, lowest,
/// how much taller the tallest is.
pub(super) const ROWS: [[f32; 5]; 3] = [
    [-31.0, 28.0, 7.0, 6.0, 4.5],
    [-57.0, 21.0, 0.0, 7.0, 8.0],
    [-94.0, 14.0, 3.0, 5.0, 12.0],
];
/// Gates: how far off, from one to the next, where the first stands, radius, its middle
/// above the floor.
pub(super) const GATE: [f32; 5] = [-44.0, 105.0, 52.0, 9.0, 6.4];
/// Ranges of mountains: where the crest runs, how high, how deep towards the viewer.
pub(super) const RANGES: [[f32; 3]; 2] = [[-165.0, 27.0, 36.0], [-255.0, 48.0, 52.0]];
/// Cells of the mountains' wire along x; `PERIOD` holds a whole number of them.
const WIRE: f32 = 6.0;

/// What a thing does in the shader (`home.z`).
const GROUNDED: f32 = -1.0;
const COLUMN: f32 = 1.0;
const CRYSTAL: f32 = 2.0;
const GATEWAY: f32 = 3.0;

/// How high the crest of range `k` stands above the floor at `x`: whole swings in `PERIOD`.
/// `ridge` of `neon.wgsl` is the same.
fn ridge(k: usize, x: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let shift = k as f32 * 2.1;
    let broad = 0.5 + 0.5 * (3.0 * turn + shift).sin();
    let peaks = 1.0 - ((7.0 * turn + shift * 2.0).sin()).abs();
    let jags = 1.0 - ((17.0 * turn + shift * 3.0).sin()).abs();
    RANGES[k][1] * (0.12 + 0.3 * broad + 0.4 * peaks * peaks + 0.18 * jags)
}

/// How high the column number `n` of a row is.
pub(super) fn column_height(row: usize, n: i32) -> f32 {
    let [_, _, _, low, more] = ROWS[row];
    low + more * (n as f32 * 0.618_034).rem_euclid(1.0)
}

/// Where a corner of range `k` stands: column `i` of the wire, row `j` (0 the foot in
/// front, `CREST` the crest).
fn summit(k: usize, i: i32, j: i32) -> Vec3 {
    const CREST: i32 = 5;
    let cells = (PERIOD / WIRE) as i32;
    let n = (i.rem_euclid(cells) * 31 + j * 57 + k as i32 * 997) as f32;
    let [z, _, deep] = RANGES[k];
    let x = i as f32 * WIRE;
    let share = j as f32 / CREST as f32;
    let inner = if j > 0 && j < CREST { 1.0 } else { 0.0 };
    let rise = if j <= CREST {
        share.powf(1.5) * (1.0 + (hash(n) - 0.5) * 0.7 * inner)
    } else {
        0.45
    };
    let aside = (hash(n + 3.0) - 0.5) * WIRE * 0.55 * inner;
    let back = if j <= CREST {
        z + deep * (1.0 - share) + (hash(n + 5.0) - 0.5) * deep * 0.14 * inner
    } else {
        z - deep * 0.5
    };
    vec3(x + aside, FLOOR - 0.4 + ridge(k, x) * rise, back)
}

/// The wire's cell from column `i` and row `j` on: two flat faces, each corner knowing its
/// place in the wire.
fn cell(piece: &mut Mesh, k: usize, i: i32, j: i32) {
    let quad = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
    let at = quad.map(|(i, j)| summit(k, i, j));
    for tri in [[0, 1, 2], [0, 2, 3]] {
        let [a, b, c] = tri.map(|c| at[c]);
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let start = piece.corners.len() as u32;
        for c in tri {
            let (u, v) = quad[c];
            piece.corner(at[c], normal, vec2(u as f32, v as f32));
        }
        piece.order.extend([start, start + 1, start + 2]);
    }
}

fn mountains(props: &mut Props) {
    const PIECE: i32 = 7;
    const DEEP: i32 = 6;
    let cells = (PERIOD / WIRE) as i32;
    let wire = (0..RANGES.len()).flat_map(|k| (0..cells).step_by(PIECE as usize).map(move |i| (k, i)));
    for (k, first) in wire {
        let mut piece = Mesh::default();
        for (i, j) in (first..first + PIECE).flat_map(|i| (0..DEEP).map(move |j| (i, j))) {
            cell(&mut piece, k, i, j);
        }
        for corner in &mut piece.corners {
            corner.hub = vec3((first as f32 + PIECE as f32 / 2.0) * WIRE, 0.0, 0.0);
        }
        let thing = along(KIND, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUNDED, k as f32])
            .rough(0.9)
            .look(Look::Summit);
        let layer = if k == 0 { Layer::Solid } else { Layer::Bare };
        props.add(KIND.part(), layer, piece, vec![thing]);
    }
}

/// The plane: pieces that move with the track, so its waves and its sinking are placed.
fn floor(props: &mut Props) {
    const PIECE: f32 = 30.0;
    const STEP: f32 = 2.0;
    let wide = (PIECE / STEP) as u32;
    // Fine near, coarse far.
    let mut deep = vec![6.0_f32];
    while *deep.last().unwrap_or(&0.0) > -330.0 {
        let z = *deep.last().unwrap_or(&0.0);
        deep.push(z - if z > -90.0 { 2.0 } else if z > -170.0 { 5.0 } else { 20.0 });
    }
    for i in 0..(PERIOD / PIECE) as u32 {
        let from = i as f32 * PIECE;
        let mut piece = Mesh::default();
        for &z in deep.iter().rev() {
            for c in 0..=wide {
                let x = from + c as f32 * STEP;
                piece.corner(vec3(x, FLOOR, z), Vec3::Y, vec2(x, z));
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
            .rough(0.9)
            .look(Look::Plane);
        props.add(KIND.part(), Layer::Bare, piece, vec![thing]);
    }
}

fn columns(props: &mut Props) {
    // Standing below the floor, so no wave opens a gap under them.
    const SUNK: f32 = 3.0;
    let (mut bodies, mut caps, mut crystals) = (Vec::new(), Vec::new(), Vec::new());
    for (row, [z, step, first, ..]) in ROWS.into_iter().enumerate() {
        for n in 0..(PERIOD / step).round() as i32 {
            let x = first + n as f32 * step;
            let high = column_height(row, n);
            let wide = 1.3 - 0.15 * row as f32;
            let seed = (n as f32 * 0.381_966 + row as f32 * 0.27).rem_euclid(1.0);
            let body = at(
                vec3(x, FLOOR + (high - SUNK) / 2.0, z),
                vec3(wide, high + SUNK, wide),
            );
            bodies.push(
                along(KIND, body, Vec3::splat(0.02), [COLUMN, high])
                    .rough(0.3)
                    .metal(0.6)
                    .seed(seed)
                    .look(Look::Column),
            );
            let top = vec3(x, FLOOR + high, z);
            caps.push(
                along(KIND, at(top, vec3(wide * 1.25, 0.09, wide * 1.25)), Vec3::splat(0.04), [0.0; 2])
                    .rough(0.25)
                    .metal(0.8),
            );
            let gem = turned(
                top + Vec3::Y * 1.3,
                vec3(0.7, 1.15, 0.7) * wide,
                Vec3::Y * PI / 4.0,
            );
            crystals.push(
                along(KIND, gem, Vec3::splat(0.02), [CRYSTAL, high])
                    .seed(seed)
                    .look(Look::Gem),
            );
        }
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.05), bodies);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.1), caps);
    let diamond = [vec2(0.0, -0.5), vec2(0.42, 0.0), vec2(0.0, 0.5)];
    props.add(KIND.part(), Layer::Bare, mesh::lathe(&diamond, 4), crystals);
}

/// The corners of a regular outline of `sides`, `radius` out, a corner on top.
fn polygon(sides: u32, radius: f32) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let (sin, cos) = (i as f32 / sides as f32 * TAU + PI / 2.0).sin_cos();
            vec2(cos, sin) * radius
        })
        .collect()
}

fn gates(props: &mut Props) {
    let [z, step, first, radius, up] = GATE;
    let outer = polygon(8, radius);
    let inner = polygon(8, radius - 0.55);
    let ring = shape::frame(&outer, &inner, 0.5);
    let small = shape::frame(&polygon(8, radius - 1.3), &polygon(8, radius - 1.42), 0.12);
    let count = (PERIOD / step).round() as i32;
    let stand = |look: Look, back: f32, n: i32| {
        let place = vec3(first + n as f32 * step, FLOOR + up, z + back);
        let seed = (n as f32 * 0.618_034).rem_euclid(1.0);
        along(KIND, at(place, Vec3::ONE), Vec3::splat(0.03), [GATEWAY, 0.0])
            .rough(0.3)
            .metal(0.7)
            .seed(seed)
            .look(look)
    };
    let rings: Vec<Thing> = (0..count).map(|n| stand(Look::Gate, 0.0, n)).collect();
    let smalls: Vec<Thing> = (0..count).map(|n| stand(Look::Tube, -2.2, n)).collect();
    props.add(KIND.part(), Layer::Solid, ring, rings);
    props.add(KIND.part(), Layer::Bare, small, smalls);
}

/// Thin rods of light that pass close: what shows how fast the train is.
fn rods(props: &mut Props) {
    const STEP: f32 = 17.5;
    const LINE: f32 = -13.0;
    const TOP: f32 = -2.7;
    let high = TOP - FLOOR + 1.0;
    let place = |i: i32| i as f32 * STEP + 4.0;
    let count = (PERIOD / STEP) as i32;
    let posts = (0..count).map(|i| {
        let by = at(vec3(place(i), TOP - high / 2.0, LINE), vec3(0.09, high, 0.09));
        along(KIND, by, Vec3::splat(0.05), [0.0; 2]).rough(0.3).metal(0.8)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.1), posts.collect());
    let tips = (0..count).map(|i| {
        let by = at(vec3(place(i), TOP, LINE), vec3(0.14, 0.5, 0.14));
        along(KIND, by, Vec3::splat(0.02), [0.0; 2])
            .seed((i as f32 * 0.618_034).rem_euclid(1.0))
            .look(Look::Tube)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.2), tips.collect());
}

/// What `neon.wgsl` shares with this file.
pub(super) fn measures() -> String {
    let [gate_z, gate_step, gate_first, gate_radius, gate_up] = GATE;
    let mut code = format!(
        "const FLOOR = {FLOOR:?};
const GATE = vec4f({gate_z:?}, {gate_step:?}, {gate_first:?}, {gate_radius:?});
const GATE_UP = {gate_up:?};
const WIRE = {WIRE:?};
"
    );
    for (i, [z, step, first, low, more]) in ROWS.into_iter().enumerate() {
        code += &format!("const ROW{i} = vec3f({z:?}, {step:?}, {first:?});\n");
        code += &format!("const HIGH{i} = vec2f({low:?}, {more:?});\n");
    }
    for (i, [z, high, _]) in RANGES.into_iter().enumerate() {
        code += &format!("const RANGE{i} = vec2f({z:?}, {high:?});\n");
    }
    code
}

impl World for Neon {
    fn props(&self, props: &mut Props) {
        floor(props);
        mountains(props);
        columns(props);
        gates(props);
        rods(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        Mood {
            sun: vec3(0.45, 0.1, 0.4),
            way: vec3(0.16, 0.22, -0.96),
            beams: 0.05,
            sky: vec3(0.025, 0.018, 0.075),
            ground: vec3(0.03, 0.008, 0.045),
            fog: Fog {
                colour: vec3(0.055, 0.010, 0.085) * (0.9 + 0.25 * low + 0.6 * here.glory),
                density: 0.0036,
                height: 20.0,
            },
            glow: vec3(0.11, 0.035, 0.22) * (0.85 + 0.3 * low),
            spill: 0.06,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let [z, step, first, _, up] = GATE;
        for x in here.every(first, step, 3) {
            let n = (here.along(x) / step).floor();
            let answers = here.takes_turn(n);
            let hit = if answers { here.sound.onset[0] } else { 0.0 };
            let colour = vec3(0.2, 0.55, 1.0) * (30.0 + 14.0 * here.sound.low + 10.0 * hit);
            let place = vec3(x, FLOOR + up - 5.0, z + 2.0);
            lamps.push(Lamp::bulb(place, 16.0, colour * weight(x)).halo(0.08));
        }
    }
}
