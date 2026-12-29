//! Crystal garden (draft): abstract, for quiet piano. Beds of clear crystals in raked white
//! sand, thin mist, giants far off. Each crystal of a bed has its own band of the sound, low
//! to high along the bed like keys, and rings when it is heard. Between another world and
//! this one the train runs along the wall of a geode.

use std::f32::consts::TAU;

use glam::{Affine3A, Quat, Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::track::STRETCHES;
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};

pub struct Crystal;

const KIND: Kind = Kind::Crystal;
/// The sand under the train.
const FLOOR: f32 = -3.6;
const PIECE: f32 = 30.0;
const FARTHEST: f32 = 120.0;
const ROWS: u32 = 70;
/// Beds of the garden along the track.
const BEDS: u32 = 120;
/// The wall at a border reaches this far to each side: more than half of `SPAN`.
const WALL_HALF: f32 = 39.0;
const WALL_AT: f32 = -5.2;

/// What `crystal_bend` does with a thing (`home.z`); the geode is `GEODE + border`.
mod moves {
    pub const STILL: f32 = 0.0;
    pub const GROUND: f32 = -1.0;
    pub const GEODE: f32 = 3.0;
    pub const MIST: f32 = 10.0;
}

const HUES: [Vec3; 6] = [
    vec3(0.62, 0.78, 1.0),
    vec3(0.86, 0.66, 1.0),
    vec3(1.0, 0.70, 0.82),
    vec3(0.62, 1.0, 0.90),
    vec3(1.0, 0.88, 0.62),
    vec3(0.92, 0.96, 1.0),
];

fn thing(by: Affine3A, tint: Vec3, what: f32, seed: f32) -> Thing {
    along(KIND, by, tint, [what, seed])
}

fn put(props: &mut Props, layer: Layer, mesh: Mesh, things: Vec<Thing>) {
    props.add(KIND.part(), layer, mesh, things);
}

/// A six-sided prism with a point, one metre high on its foot and half a metre across; its
/// faces flat. `uv`: across a face, and the height.
fn prism() -> Mesh {
    const SIDES: u32 = 6;
    let mut out = Mesh::default();
    let ring = |i: u32, r: f32, y: f32| {
        let a = i as f32 / SIDES as f32 * TAU;
        vec3(a.cos() * r, y, a.sin() * r)
    };
    for i in 0..SIDES {
        let (a, b) = (ring(i, 0.2, 0.0), ring(i + 1, 0.2, 0.0));
        let (c, d) = (ring(i, 0.25, 0.74), ring(i + 1, 0.25, 0.74));
        let tip = vec3(0.03, 1.0, 0.02);
        for points in [[a, b, d].as_slice(), &[a, d, c], &[c, d, tip]] {
            let normal = (points[2] - points[0])
                .cross(points[1] - points[0])
                .normalize_or_zero();
            let first = out.corners.len() as u32;
            for p in points {
                // How far across the face: 0 at one edge, 1 at the other.
                let side = (ring(i + 1, 1.0, 0.0) - ring(i, 1.0, 0.0)).normalize();
                let wide = 0.25;
                let across = ((*p - ring(i, 0.25, p.y)).dot(side) / wide).clamp(0.0, 1.0);
                out.corner(*p, normal, vec2(across, p.y));
            }
            out.order.extend([first, first + 1, first + 2]);
        }
    }
    // Wound to be seen from outside.
    let [a, b, c] = [0, 1, 2].map(|i| out.corners[out.order[i] as usize].at);
    let outward = vec3(a.x + b.x + c.x, 0.0, a.z + b.z + c.z);
    if (b - a).cross(c - a).dot(outward) < 0.0 {
        out.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
    for corner in &mut out.corners {
        if corner.normal.dot(vec3(corner.at.x, 0.1, corner.at.z)) < 0.0 {
            corner.normal = -corner.normal;
        }
    }
    out
}

/// Noise that repeats with the period.
fn rugged(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::fbm(vec3(turn.cos() * radius, turn.sin() * radius, z / long))
}

fn height(x: f32, z: f32) -> f32 {
    let out = smoothstep(7.0, 18.0, -z);
    let swell = (rugged(x, z, 16.0) - 0.5) * 3.6 + (rugged(x, z, 6.0) - 0.5) * 0.8;
    FLOOR + swell * out + smoothstep(60.0, 110.0, -z) * 2.0
}

fn floor_piece(from: f32) -> Mesh {
    let wide = (PIECE / 1.5) as u32;
    let depth = |row: u32| -1.5 - (FARTHEST - 1.5) * (row as f32 / ROWS as f32).powf(1.4);
    let mut piece = Mesh::default();
    for row in 0..=ROWS {
        let z = depth(row);
        for i in 0..=wide {
            let x = from + i as f32 * 1.5;
            let across = height(x + 0.5, z) - height(x - 0.5, z);
            let back = height(x, z + 0.5) - height(x, z - 0.5);
            let normal = vec3(-across, 1.0, -back).normalize_or(Vec3::Y);
            piece.corner(vec3(x, height(x, z), z), normal, vec2(x, z));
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

fn floor(props: &mut Props) {
    for i in 0..(PERIOD / PIECE) as u32 {
        let flat = thing(at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, moves::GROUND, 0.0)
            .rough(0.95)
            .look(Look::Gravel);
        put(props, Layer::Bare, floor_piece(i as f32 * PIECE), vec![flat]);
    }
}

/// Where the beds lie: place, how wide, chance.
fn beds() -> impl Iterator<Item = (Vec3, f32, f32)> {
    (0..BEDS).map(|i| {
        let n = i as f32 * 3.71 + 0.3;
        let x = i as f32 * PERIOD / BEDS as f32 + (hash(n) - 0.5) * 4.0;
        // Golden steps in depth: near and far take turns.
        let z = -6.5 - (i as f32 * 0.618_034).fract().powf(1.5) * 30.0;
        let wide = 1.4 + 2.2 * hash(n + 1.0);
        (vec3(x, height(x, z), z), wide, n)
    })
}

/// A crystal of `tall` metres standing at `foot`, leaning by `lean`; `seed` is its band.
fn crystal(foot: Vec3, tall: f32, thick: f32, lean: Vec3, hue: Vec3, band: f32) -> Thing {
    let way = (Vec3::Y + lean).normalize();
    let by = Affine3A::from_scale_rotation_translation(
        vec3(thick, tall, thick),
        Quat::from_rotation_arc(Vec3::Y, way) * Quat::from_rotation_y(band * 17.0),
        foot - way * 0.12 * tall.min(1.0),
    );
    thing(by, hue, moves::STILL, band.clamp(0.0, 0.999))
        .rough(0.06)
        .look(Look::Clear)
}

fn gardens(props: &mut Props) {
    let (mut great, mut small) = (Vec::new(), Vec::new());
    for (i, (place, wide, n)) in beds().enumerate() {
        let hue = HUES[i % HUES.len()];
        let other = HUES[(i + 2) % HUES.len()];
        // The great ones: low keys left, high keys right.
        let count = 7 + (hash(n + 2.0) * 8.0) as u32;
        for k in 0..count {
            let m = n * 1.3 + k as f32 * 7.7;
            let key = k as f32 / count as f32;
            let off = vec3(
                (key - 0.5) * wide * 1.6 + (hash(m) - 0.5) * 0.4,
                0.0,
                (hash(m + 1.0) - 0.5) * wide,
            );
            let middle = 1.0 - (key - 0.5).abs() * 1.3;
            let tall = (0.6 + 2.8 * hash(m + 2.0).powf(1.5)) * middle * (1.2 - 0.5 * key);
            let lean = vec3(off.x * 0.35 + (hash(m + 3.0) - 0.5) * 0.25, 0.0, (hash(m + 4.0) - 0.5) * 0.3);
            let tint = if hash(m + 5.0) > 0.75 { other } else { hue };
            let thick = tall * (0.42 + 0.3 * hash(m + 6.0));
            great.push(crystal(place + off, tall, thick, lean, tint, key));
        }
        // Splinters round them.
        for k in 0..34 {
            let m = n * 2.9 + k as f32 * 3.3;
            let a = hash(m) * TAU;
            let far = wide * (0.35 + 0.9 * hash(m + 1.0));
            let off = vec3(a.cos() * far, 0.0, a.sin() * far * 0.6);
            let foot = place + off;
            let foot = vec3(foot.x, height(foot.x, foot.z), foot.z);
            let tall = 0.08 + 0.55 * hash(m + 2.0).powi(3);
            let lean = off.normalize_or_zero() * (0.2 + 0.9 * hash(m + 3.0));
            let band = (off.x / wide / 1.6 + 0.5).clamp(0.0, 1.0);
            small.push(crystal(foot, tall, tall * 0.45, lean, hue, band));
        }
    }
    put(props, Layer::Solid, prism(), great);
    put(props, Layer::Bare, prism(), small);
}

/// Loose grains and splinters strewn over the sand.
fn strewn(props: &mut Props) {
    let things = (0..5000).map(|i| {
        let n = i as f32 * 0.913 + 5.0;
        let x = hash(n) * PERIOD;
        let z = -5.0 - hash(n + 1.0).powf(1.5) * 34.0;
        let size = 0.04 + 0.16 * hash(n + 2.0).powi(3);
        let by = turned(
            vec3(x, height(x, z) + size * 0.15, z),
            vec3(size * 1.2, size * 0.6, size),
            vec3(0.0, hash(n + 3.0) * TAU, 0.0),
        );
        let tint = if hash(n + 4.0) > 0.85 {
            HUES[(hash(n + 5.0) * 5.99) as usize] * 0.6
        } else {
            vec3(0.45, 0.43, 0.45) * (0.5 + hash(n + 6.0))
        };
        thing(by, tint, moves::STILL, hash(n + 7.0)).rough(0.6)
    });
    let things = things.collect();
    put(props, Layer::Bare, mesh::boulder(4.0, 5), things);
}

/// Giants far off, pale in the mist.
fn giants(props: &mut Props) {
    let things = (0..46).map(|i| {
        let n = i as f32 * 5.17 + 1.0;
        let x = i as f32 * PERIOD / 46.0 + (hash(n) - 0.5) * 8.0;
        let z = -48.0 - hash(n + 1.0) * 50.0;
        let tall = 6.0 + 17.0 * hash(n + 2.0).powi(2);
        let lean = vec3((hash(n + 3.0) - 0.5) * 0.6, 0.0, (hash(n + 4.0) - 0.5) * 0.3);
        let thick = tall * (0.3 + 0.25 * hash(n + 6.0));
        crystal(vec3(x, height(x, z), z), tall, thick, lean, HUES[i % HUES.len()], hash(n + 5.0))
    });
    let things = things.collect();
    put(props, Layer::Bare, prism(), things);
}

/// Banks of mist: soft sheets that stand in the garden.
fn mist(props: &mut Props) {
    let mut sheet = Mesh::default();
    for (x, y) in [(-0.5, 0.0), (0.5, 0.0), (-0.5, 1.0), (0.5, 1.0)] {
        sheet.corner(vec3(x, y, 0.0), Vec3::Z, vec2(x + 0.5, y));
    }
    sheet.order.extend([0, 1, 3, 0, 3, 2]);
    let things = (0..54).map(|i| {
        let n = i as f32 * 4.4 + 2.0;
        let x = i as f32 * PERIOD / 54.0 + (hash(n) - 0.5) * 6.0;
        let z = -12.0 - (i % 3) as f32 * 13.0 - hash(n + 1.0) * 6.0;
        let by = at(
            vec3(x, FLOOR - 0.4, z),
            vec3(14.0 + 14.0 * hash(n + 2.0), 2.0 + 2.6 * hash(n + 3.0), 1.0),
        );
        thing(by, Vec3::ONE, moves::MIST, hash(n + 4.0)).look(Look::Haze)
    });
    let things = things.collect();
    put(props, Layer::Sheet, sheet, things);
}

/// The broken rock of a geode's wall, every border's.
fn rocks() -> Vec<Thing> {
    let mut out = Vec::new();
    for border in 0..STRETCHES as u32 - 1 {
        let code = moves::GEODE + border as f32;
        for i in 0..420 {
            let n = i as f32 * 2.77 + 9.0;
            let x = ((i as f32 * 0.618_034).fract() * 2.0 - 1.0) * WALL_HALF;
            let y = -4.0 + (i as f32 * 0.414_214).fract() * 8.6;
            let size = 1.3 + 1.6 * hash(n);
            let by = turned(
                vec3(x, y, WALL_AT - 0.55),
                vec3(size * 1.2, size, size * 0.3),
                vec3(hash(n + 1.0) * TAU, hash(n + 2.0), hash(n + 3.0) * TAU),
            );
            let tint = vec3(0.11, 0.075, 0.13) * (0.4 + 1.6 * hash(n + 4.0));
            out.push(thing(by, tint, code, hash(n + 5.0)).rough(0.55));
        }
    }
    out
}

/// The wall of a geode along a border: dark rock full of crystals, so long that all of the
/// change lies behind it.
fn geode(props: &mut Props) {
    let (mut walls, mut grown) = (Vec::new(), Vec::new());
    for border in 0..STRETCHES as u32 - 1 {
        let code = moves::GEODE + border as f32;
        let slabs = (WALL_HALF * 2.0 / 6.0) as u32;
        for i in 0..slabs {
            let x = (i as f32 + 0.5) * 6.0 - WALL_HALF;
            let by = at(vec3(x, 0.5, WALL_AT - 0.6), vec3(6.05, 14.0, 0.5));
            walls.push(thing(by, vec3(0.09, 0.07, 0.11), code, hash(x)).rough(0.9));
        }
        for i in 0..1800 {
            let n = i as f32 * 1.91 + 3.0;
            // Clusters that open like flowers.
            let knot = (i / 8) as f32;
            let x = ((knot * 0.618_034).fract() * 2.0 - 1.0) * (WALL_HALF - 1.0);
            let y = -3.8 + (knot * 0.414_214).fract() * 8.0;
            let a = (i % 8) as f32 / 8.0 * TAU + knot * 2.3;
            let way = vec3(a.cos(), a.sin(), 0.35 + 0.7 * hash(n)).normalize();
            let long = 0.2 + 0.7 * hash(n + 1.0).powi(2) + 0.8 * hash(knot).powi(2);
            let by = Affine3A::from_scale_rotation_translation(
                vec3(long * 0.55, long, long * 0.55),
                Quat::from_rotation_arc(Vec3::Y, way),
                vec3(x, y, WALL_AT + 0.3 * hash(knot + 2.0)),
            );
            let hue = HUES[(hash(knot + 1.0) * 5.99) as usize];
            grown.push(
                thing(by, hue * 0.8, code, hash(n + 2.0))
                    .rough(0.06)
                    .look(Look::Clear),
            );
        }
    }
    put(props, Layer::Bare, mesh::block(0.02), walls);
    put(props, Layer::Bare, mesh::boulder(2.0, 7), rocks());
    put(props, Layer::Bare, prism(), grown);
}

impl World for Crystal {
    fn props(&self, props: &mut Props) {
        floor(props);
        gardens(props);
        strewn(props);
        giants(props);
        geode(props);
        mist(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let full = here.sound.swell;
        Mood {
            sun: vec3(2.4, 1.6, 1.05),
            way: vec3(-0.62, 0.45, -0.35),
            beams: 0.03,
            sky: vec3(0.16, 0.19, 0.4) * (0.9 + 0.2 * full),
            ground: vec3(0.14, 0.11, 0.15),
            fog: Fog {
                colour: vec3(0.3, 0.22, 0.36),
                density: 0.008,
                height: 30.0,
            },
            glow: vec3(0.11, 0.09, 0.13),
            spill: 0.0,
        }
    }

    fn lamps(&self, _: &Here, _: &dyn Fn(f32) -> f32, _: &mut Vec<Lamp>) {}
}
