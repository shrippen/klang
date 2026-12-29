//! A rain forest at dusk, after the theme parks (draft, #166): the track on a shelf above a
//! river, giant trees and vines, cliffs with waterfalls, a stone head, a rope bridge.
//!
//! ```text
//!   seen along the track                                 cliff ||falls
//!     eye o      vines                       canopy  ____|
//!     ___\  ferns |                      ___/#####__/
//!         \_______|______  river  ______/
//! ```

use std::f32::consts::TAU;

use glam::{Affine3A, Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::flora::{self, Cut};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, kelvin, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};

pub struct Jungle;

const KIND: Kind = Kind::Jungle;
/// The ground by the track, and the river's level (`RIVER` of `jungle.wgsl`).
const LEDGE: f32 = -2.05;
const RIVER: f32 = -16.4;
const END: f32 = -180.0;
/// Waterfalls: place along, depth of the cliff, half their width.
const FALLS: [[f32; 3]; 3] = [[92.0, -74.0, 7.5], [236.0, -92.0, 5.0], [340.0, -64.0, 6.0]];
/// How high the cliffs stand above the ground before them.
const CLIFF: f32 = 27.0;
/// Where the stone head and the rope bridge are.
const IDOL: Vec2 = vec2(182.0, -52.0);
const BRIDGE: [f32; 2] = [246.0, 292.0];
const BRIDGE_Z: f32 = -27.0;

/// What `home.z` says to `jungle_bend`.
const PROP: f32 = 0.0;
const GROUND: f32 = 1.0;
const LEAF: f32 = 2.0;
const BIRD: f32 = 3.0;
const RAIN: f32 = 4.0;

/// Noise that repeats with the period, a cell `long` metres.
fn rounded(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::noise(vec3(
        turn.cos() * radius + 11.0,
        turn.sin() * radius + 5.0,
        z / long,
    ))
}

/// Metres to the shorter side round the period.
fn apart(a: f32, b: f32) -> f32 {
    (a - b + PERIOD / 2.0).rem_euclid(PERIOD) - PERIOD / 2.0
}

/// The middle of the river.
fn river(x: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    -36.0 + 5.0 * (3.0 * turn).sin() + 2.5 * (7.0 * turn + 1.0).sin()
}

/// How much of the cliff round a waterfall is at `x`, 0..1.
fn wall(x: f32, place: f32) -> f32 {
    (-(apart(x, place) / 24.0).powi(4)).exp()
}

fn height(x: f32, z: f32) -> f32 {
    // Depth, height: down to the river, up the far side.
    const SHAPE: [[f32; 2]; 8] = [
        [3.6, -2.05],
        [4.6, -2.4],
        [14.0, -11.0],
        [27.0, -17.5],
        [48.0, -17.0],
        [75.0, -10.0],
        [120.0, 2.0],
        [180.0, 14.0],
    ];
    let deep = -z - (river(x) + 36.0) * smoothstep(12.0, 28.0, -z);
    let base = SHAPE.windows(2).fold(LEDGE, |y, two| {
        let [from, to] = [two[0], two[1]];
        if deep <= from[0] {
            return y;
        }
        let share = smoothstep(from[0], to[0], deep);
        from[1] + (to[1] - from[1]) * share
    });
    let free = smoothstep(7.0, 20.0, -z);
    let hills = (rounded(x, z, 26.0) - 0.5) * 15.0 * smoothstep(40.0, 80.0, -z);
    let lumps = (rounded(x, z, 9.0) - 0.5) * 4.0 + (rounded(x, z, 3.0) - 0.5) * 1.3;
    let lift: f32 = FALLS
        .iter()
        .map(|[place, face, wide]| {
            // Behind the fall the face is straight, beside it ragged.
            let ragged = (rounded(x, z, 5.0) - 0.5) * 9.0 * smoothstep(*wide, wide * 2.5, apart(x, *place).abs());
            CLIFF * wall(x, *place) * smoothstep(-face - 2.0, -face + 3.5, -z + ragged)
        })
        .fold(0.0, f32::max);
    let ledges = (lift / 6.0).floor() * 6.0 + smoothstep(0.25, 0.75, (lift / 6.0).fract()) * 6.0;
    base + (hills + lumps) * free + lift * 0.55 + ledges * 0.45
}

fn thing(by: Affine3A, tint: Vec3, more: [f32; 2]) -> Thing {
    along(KIND, by, tint, more)
}

fn upward(piece: &mut Mesh) {
    let [a, b, c] = [0, 1, 2].map(|i| piece.corners[piece.order[i] as usize].at);
    if (b - a).cross(c - a).y < 0.0 {
        piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
}

fn ground(props: &mut Props) {
    const WIDE: u32 = 20;
    const DEEP: u32 = 120;
    const STEP: f32 = 1.5;
    let depth = |row: u32| -1.0 + (END + 1.0) * (row as f32 / DEEP as f32).powf(1.2);
    for i in 0..(PERIOD / (WIDE as f32 * STEP)) as u32 {
        let from = i as f32 * WIDE as f32 * STEP;
        let mut piece = Mesh::default();
        for row in 0..=DEEP {
            let z = depth(row);
            for k in 0..=WIDE {
                let x = from + k as f32 * STEP;
                let across = height(x + 0.7, z) - height(x - 0.7, z);
                let back = height(x, z + 0.7) - height(x, z - 0.7);
                let normal = vec3(-across / 1.4, 1.0, -back / 1.4).normalize();
                piece.corner(vec3(x, height(x, z), z), normal, vec2(x, z));
            }
        }
        mesh::grid(&mut piece, 0, WIDE + 1, DEEP + 1);
        for corner in &mut piece.corners {
            corner.hub = vec3(from + WIDE as f32 * STEP / 2.0, 0.0, 0.0);
        }
        upward(&mut piece);
        let by = thing(at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUND, 0.0]).look(Look::Soil);
        props.add(KIND.part(), Layer::Solid, piece, vec![by]);
    }
}

/// The nearest the rock comes to the window at height `y`, searched from well before it.
fn front(x: f32, y: f32, face: f32) -> f32 {
    let mut z = face + 14.0;
    while z > face - 8.0 && height(x, z) < y {
        z -= 0.5;
    }
    z
}

/// Curtains of water down the cliffs: each row lies before all the rock behind it, so no
/// stone cuts its outline. `jungle_falls` frays the sides.
fn falls(props: &mut Props) {
    for [place, face, wide] in FALLS {
        const ACROSS: u32 = 16;
        const DOWN: u32 = 60;
        let foot = height(place, face + 11.0) - 1.0;
        let head = height(place, face - 7.0) + 0.5;
        let mut sheet = Mesh::default();
        let mut out = face - 8.0;
        for row in 0..=DOWN {
            let t = row as f32 / DOWN as f32;
            let y = head + (foot - head) * t;
            // Wider towards the foot, with room for the frayed sides.
            let spread = wide * (0.95 + 1.15 * t * t);
            let across = |i: u32| place + (i as f32 / ACROSS as f32 - 0.5) * 2.0 * spread;
            // Water only goes outwards on its way down.
            out = (0..=ACROSS)
                .map(|i| front(across(i), y, face) + 0.8)
                .fold(out, f32::max);
            for i in 0..=ACROSS {
                let u = i as f32 / ACROSS as f32;
                let bulge = (u * std::f32::consts::PI).sin() * 1.2;
                sheet.corner(vec3(across(i), y, out + bulge), Vec3::Z, vec2(u, t));
            }
        }
        mesh::grid(&mut sheet, 0, ACROSS + 1, DOWN + 1);
        for corner in &mut sheet.corners {
            corner.hub = vec3(place, 0.0, 0.0);
        }
        // Seen from the front.
        let [a, b, c] = [0, 1, 2].map(|i| sheet.corners[sheet.order[i] as usize].at);
        if (b - a).cross(c - a).z < 0.0 {
            sheet.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
        }
        let by = thing(at(Vec3::ZERO, Vec3::ONE), vec3(0.45, 0.66, 0.7), [PROP, 0.0])
            .look(Look::Falls)
            .rough(0.3);
        props.add(KIND.part(), Layer::Bare, sheet, vec![by]);
    }
}

/// Whether nothing may grow at `(x, z)`: the river, before the falls, round the stone head.
fn kept_clear(x: f32, z: f32) -> bool {
    let wet = (z - river(x)).abs() < 6.5;
    let before = FALLS
        .iter()
        .any(|[place, face, wide]| apart(x, *place).abs() < wide + 4.0 + (z - face).max(0.0) * 0.12 && z > face - 6.0 && z < -30.0);
    let idol = apart(x, IDOL.x).abs() < 13.0 && z > IDOL.y - 6.0 && z < -12.0;
    wet || before || idol
}

/// Leaf greens by patches of the wood: deep, yellow, blue, and rare flowering ones.
fn green(x: f32, z: f32, n: f32) -> Vec3 {
    let patch = rounded(x, z, 31.0) + (hash(n) - 0.5) * 0.35;
    let deep = vec3(0.004, 0.05, 0.022);
    let tone = if patch < 0.4 {
        deep.lerp(vec3(0.002, 0.035, 0.06), hash(n + 1.0))
    } else if patch < 0.66 {
        deep.lerp(vec3(0.035, 0.14, 0.006), hash(n + 1.0))
    } else {
        vec3(0.085, 0.16, 0.004).lerp(vec3(0.18, 0.11, 0.003), hash(n + 1.0))
    };
    if hash(n + 2.0) > 0.975 {
        vec3(0.28, 0.035, 0.05)
    } else {
        tone * (0.8 + 0.6 * hash(n + 3.0))
    }
}

/// The carpet of crowns and bushes over the slopes.
fn canopy(props: &mut Props) {
    let mut near = [Vec::new(), Vec::new(), Vec::new()];
    let mut far = [Vec::new(), Vec::new()];
    for i in 0..3200 {
        let n = i as f32 * 1.37;
        let x = hash(n) * PERIOD;
        let z = -10.0 - hash(n + 1.0).powf(0.85) * (-END - 12.0);
        if kept_clear(x, z) || rounded(x, z, 8.0) < 0.3 {
            continue;
        }
        let distant = smoothstep(25.0, 110.0, -z);
        let size = (1.25 + 3.0 * distant) * (0.6 + 0.9 * hash(n + 2.0).powi(2));
        let y = height(x, z);
        // Before the window they stay low.
        let size = if z > -26.0 { size.min((-y - 1.5) * 0.55) } else { size };
        if size < 0.5 {
            continue;
        }
        let tall = 0.75 + 0.5 * hash(n + 3.0);
        let by = turned(
            vec3(x, y + size * tall * 0.55, z),
            vec3(size, size * tall, size),
            vec3(0.0, hash(n + 4.0) * TAU, (hash(n + 5.0) - 0.5) * 0.3),
        );
        let tree = thing(by, green(x, z, n), [LEAF, hash(n + 6.0)])
            .look(Look::Leaf)
            .rough(0.65);
        if z > -62.0 {
            near[i % 3].push(tree);
        } else {
            far[i % 2].push(tree);
        }
    }
    for (i, things) in near.into_iter().enumerate() {
        let head = flora::clump(i as f32 + 1.0, 64, 0.48);
        props.add(KIND.part(), Layer::Bare, head, things);
    }
    for (i, things) in far.into_iter().enumerate() {
        let head = flora::clump(i as f32 + 8.0, 24, 0.74);
        props.add(KIND.part(), Layer::Bare, head, things);
    }
}

/// Where the giants stand: place along, depth, thickness of their foot.
fn giants() -> impl Iterator<Item = (f32, f32, f32)> {
    (0..22).filter_map(|i| {
        let n = i as f32 * 7.7;
        let x = i as f32 * PERIOD / 22.0 + (hash(n) - 0.5) * 11.0;
        let z = -16.0 - hash(n + 1.0).powf(1.3) * 62.0;
        let near = FALLS.iter().any(|[place, ..]| apart(x, *place).abs() < 13.0);
        let idol = apart(x, IDOL.x).abs() < 17.0;
        (!near && !idol && (z - river(x)).abs() > 7.0).then(|| (x, z, 1.5 + 2.2 * hash(n + 2.0)))
    })
}

/// The giants: trunk, a crown high up, vines, shelves of fungus that glow.
fn trees(props: &mut Props) {
    let mut trunks = [Vec::new(), Vec::new()];
    let (mut crowns, mut vines, mut shelves) = (Vec::new(), [Vec::new(), Vec::new()], Vec::new());
    for (i, (x, z, wide)) in giants().enumerate() {
        let n = i as f32 * 11.3;
        let foot = height(x, z) - 0.8;
        let tall = 30.0 + 22.0 * hash(n);
        let by = turned(
            vec3(x, foot, z),
            vec3(wide, tall, wide),
            vec3(0.0, hash(n + 1.0) * TAU, (hash(n + 2.0) - 0.5) * 0.14),
        );
        let bark = vec3(0.09, 0.055, 0.035).lerp(vec3(0.13, 0.11, 0.08), hash(n + 3.0));
        trunks[i % 2].push(thing(by, bark, [PROP, 0.0]).look(Look::Bark).rough(0.9));
        for c in 0..11 {
            let m = n + 20.0 + c as f32 * 3.3;
            let size = 2.6 + 3.2 * hash(m);
            let off = vec3(
                (hash(m + 1.0) - 0.5) * 13.0,
                tall * (0.6 + 0.4 * hash(m + 2.0)),
                (hash(m + 3.0) - 0.5) * 8.0,
            );
            let by = turned(
                vec3(x, foot, z) + off,
                vec3(size, size * 0.6, size),
                Vec3::Y * hash(m + 4.0) * TAU,
            );
            crowns.push(thing(by, green(x, z, m) * 0.8, [LEAF, hash(m + 5.0)]).look(Look::Leaf));
        }
        for v in 0..7 {
            let m = n + 60.0 + v as f32 * 2.9;
            let head = foot + tall * (0.3 + 0.45 * hash(m));
            let long = 6.0 + 13.0 * hash(m + 1.0);
            let place = vec3(x + (hash(m + 2.0) - 0.5) * 9.0, head, z + wide * 0.4 + hash(m + 3.0) * 2.0);
            let by = turned(place, vec3(long * 0.7, long, long * 0.7), Vec3::Y * hash(m + 4.0) * TAU);
            vines[v % 2].push(thing(by, vec3(0.04, 0.09, 0.02), [LEAF, hash(m + 5.0)]).look(Look::Leaf));
        }
        for s in 0..6 {
            let m = n + 90.0 + s as f32 * 1.9;
            let up = 1.5 + 9.0 * hash(m);
            let angle = 1.57 + (hash(m + 1.0) - 0.5) * 2.0;
            let off = vec3(angle.cos(), 0.0, angle.sin()) * wide * 0.47;
            let size = 0.5 + 0.8 * hash(m + 2.0);
            let by = at(vec3(x, foot + up, z) + off, vec3(size, size * 0.45, size));
            shelves.push(shroom(by, m));
        }
    }
    for (i, things) in trunks.into_iter().enumerate() {
        props.add(KIND.part(), Layer::Solid, flora::trunk(i as f32 * 2.3 + 1.0), things);
    }
    props.add(KIND.part(), Layer::Bare, flora::clump(21.0, 100, 0.37), crowns);
    for (i, things) in vines.into_iter().enumerate() {
        props.add(KIND.part(), Layer::Bare, flora::vine(i as f32 + 1.0), things);
    }
    props.add(KIND.part(), Layer::Bare, flora::shroom(), shelves);
}

fn shroom(by: Affine3A, n: f32) -> Thing {
    let tints = [vec3(0.05, 0.7, 0.8), vec3(0.45, 0.15, 0.9), vec3(0.05, 0.85, 0.35)];
    let tint = tints[(hash(n + 7.0) * 2.99) as usize];
    thing(by, tint, [PROP, hash(n + 8.0)])
        .seed(hash(n + 9.0))
        .glow(1.6)
        .look(Look::Shroom)
}

/// Ferns and broad leaves over the near slope, then blossoms and toadstools.
fn undergrowth(props: &mut Props) {
    // Two shapes each of fern and broad leaf, near and far.
    let mut plants: [Vec<Thing>; 8] = Default::default();
    for i in 0..2800 {
        let n = i as f32 * 2.11;
        let x = hash(n) * PERIOD;
        let z = -4.6 - hash(n + 1.0).powf(1.6) * 50.0;
        if (z - river(x)).abs() < 6.0 {
            continue;
        }
        let y = height(x, z);
        // Right by the window the leaves stay below the sill's view.
        let size = (0.7 + 1.6 * hash(n + 2.0)) * (0.55 + 0.45 * smoothstep(5.0, 16.0, -z));
        let by = turned(
            vec3(x, y - 0.1, z),
            Vec3::splat(size),
            vec3((hash(n + 3.0) - 0.5) * 0.3, hash(n + 4.0) * TAU, 0.0),
        );
        let plant = thing(by, green(x, z, n) * 1.25, [LEAF, hash(n + 5.0)])
            .look(Look::Leaf)
            .rough(0.55);
        let kind = usize::from(rounded(x, z, 6.0) >= 0.52);
        let far = usize::from(z < -17.0);
        plants[far * 4 + kind * 2 + i % 2].push(plant);
    }
    for (i, things) in plants.into_iter().enumerate() {
        let cut = if i < 4 { Cut::Fine } else { Cut::Coarse };
        let seed = (i % 4) as f32 + 1.0;
        let mesh = if i % 4 < 2 {
            flora::fern(seed, cut)
        } else {
            flora::broad(seed + 2.0, cut)
        };
        props.add(KIND.part(), Layer::Bare, mesh, things);
    }
    blossoms(props);
}

/// Blossoms and toadstools in clusters that shine.
fn blossoms(props: &mut Props) {
    let tints = [
        vec3(1.0, 0.08, 0.45),
        vec3(1.0, 0.38, 0.02),
        vec3(0.12, 0.55, 1.0),
        vec3(0.95, 0.8, 0.05),
    ];
    let (mut flowers, mut shrooms) = (Vec::new(), Vec::new());
    for c in 0..220 {
        let n = c as f32 * 5.93;
        let x = hash(n) * PERIOD;
        let z = -4.8 - hash(n + 1.0).powf(1.4) * 40.0;
        if (z - river(x)).abs() < 5.0 {
            continue;
        }
        let tint = tints[(hash(n + 2.0) * 3.99) as usize];
        for i in 0..7 {
            let m = n + 10.0 + i as f32 * 0.77;
            let (px, pz) = (x + (hash(m) - 0.5) * 2.2, z + (hash(m + 1.0) - 0.5) * 1.6);
            let y = height(px, pz);
            if c % 3 == 0 {
                let size = 0.18 + 0.4 * hash(m + 2.0);
                shrooms.push(shroom(at(vec3(px, y - 0.03, pz), Vec3::splat(size)), m));
                continue;
            }
            let size = 0.14 + 0.26 * hash(m + 2.0).powi(2);
            // On stalks above the leaves, their faces to the window.
            let by = turned(
                vec3(px, y + 0.6 + 0.9 * hash(m + 3.0), pz),
                Vec3::splat(size),
                vec3(0.3 + 1.1 * hash(m + 4.0), hash(m + 5.0) * TAU, (hash(m + 8.0) - 0.5) * 0.9),
            );
            flowers.push(
                thing(by, tint, [LEAF, hash(m + 6.0)])
                    .seed(hash(m + 7.0))
                    .glow(1.0)
                    .look(Look::Bloom),
            );
        }
    }
    props.add(KIND.part(), Layer::Bare, flora::blossom(), flowers);
    props.add(KIND.part(), Layer::Bare, flora::shroom(), shrooms);
}

/// What makes the wood a show: toadstools as high as a house on the banks, and great
/// blossoms up in the crowns.
fn wonders(props: &mut Props) {
    let (mut shrooms, mut flowers) = (Vec::new(), Vec::new());
    for c in 0..34 {
        let n = c as f32 * 9.17;
        let x = hash(n) * PERIOD;
        let z = -13.0 - hash(n + 1.0) * 34.0;
        if (z - river(x)).abs() < 5.0 {
            continue;
        }
        let tall = 1.6 + 3.8 * hash(n + 2.0).powi(2);
        for i in 0..4 {
            let m = n + 5.0 + i as f32 * 1.3;
            let size = tall * if i == 0 { 1.0 } else { 0.3 + 0.4 * hash(m) };
            let (px, pz) = (x + (hash(m + 1.0) - 0.5) * tall * 1.8, z + (hash(m + 2.0) - 0.3) * tall);
            let by = turned(
                vec3(px, height(px, pz) - 0.1, pz),
                vec3(size, size * 1.25, size),
                vec3((hash(m + 3.0) - 0.5) * 0.35, 0.0, (hash(m + 4.0) - 0.5) * 0.35),
            );
            shrooms.push(shroom(by, m));
        }
    }
    let tints = [vec3(1.0, 0.07, 0.4), vec3(1.0, 0.36, 0.02), vec3(0.1, 0.6, 1.0), vec3(0.7, 0.12, 1.0)];
    for c in 0..90 {
        let n = c as f32 * 13.7;
        let x = hash(n) * PERIOD;
        let z = -18.0 - hash(n + 1.0) * 66.0;
        if kept_clear(x, z) {
            continue;
        }
        let tint = tints[(hash(n + 2.0) * 3.99) as usize];
        let top = height(x, z) + 2.0 + 3.0 * hash(n + 3.0);
        for i in 0..9 {
            let m = n + 4.0 + i as f32 * 0.93;
            let off = vec3(hash(m) - 0.5, (hash(m + 1.0) - 0.5) * 0.6, hash(m + 2.0) - 0.5) * 4.2;
            let by = turned(
                vec3(x, top, z) + off,
                Vec3::splat(0.4 + 0.7 * hash(m + 3.0).powi(2)),
                vec3(0.7 + 0.8 * hash(m + 4.0), hash(m + 5.0) * TAU, 0.0),
            );
            flowers.push(
                thing(by, tint, [LEAF, hash(m + 6.0)])
                    .seed(hash(n + 7.0))
                    .glow(1.0)
                    .look(Look::Bloom),
            );
        }
    }
    props.add(KIND.part(), Layer::Bare, flora::shroom(), shrooms);
    props.add(KIND.part(), Layer::Bare, flora::blossom(), flowers);
}

/// Palms on the banks.
fn palms(props: &mut Props) {
    let (mut stems, mut crowns) = (Vec::new(), Vec::new());
    for i in 0..46 {
        let n = i as f32 * 8.3;
        let x = hash(n) * PERIOD;
        let z = -14.0 - hash(n + 1.0) * 44.0;
        if kept_clear(x, z) {
            continue;
        }
        let tall = 6.0 + 8.0 * hash(n + 2.0);
        let lean = (hash(n + 3.0) - 0.5) * 0.4;
        let foot = vec3(x, height(x, z) - 0.3, z);
        let turn = glam::Quat::from_rotation_z(lean);
        let stem = turned(foot, vec3(0.42, tall, 0.42), Vec3::Z * lean);
        stems.push(thing(stem, vec3(0.11, 0.08, 0.05), [PROP, 0.0]).look(Look::Bark));
        let by = turned(
            foot + turn * (Vec3::Y * tall),
            Vec3::splat(2.6 + 2.0 * hash(n + 4.0)),
            vec3(0.0, hash(n + 5.0) * TAU, lean * 0.5),
        );
        crowns.push(thing(by, green(x, z, n) * 1.3, [LEAF, hash(n + 6.0)]).look(Look::Leaf));
    }
    let mut stem = Mesh::default();
    stem.join(&mesh::tube(0.32, 9), at(vec3(0.0, 0.5, 0.0), Vec3::ONE), Vec3::ONE);
    props.add(KIND.part(), Layer::Solid, stem, stems);
    props.add(KIND.part(), Layer::Bare, flora::palm_crown(), crowns);
}

/// A great stone head in the wood, its eyes alight.
fn idol(props: &mut Props) {
    let (x, z) = (IDOL.x, IDOL.y);
    let foot = height(x, z + 4.0) - 1.0;
    let stone = vec3(0.13, 0.15, 0.11);
    let mut blocks = Vec::new();
    let mut add = |place: Vec3, size: Vec3, tint: Vec3| {
        blocks.push(
            thing(at(vec3(x, foot, z) + place, size), tint, [PROP, 0.0])
                .look(Look::Idol)
                .rough(0.9),
        );
    };
    // Steps, head, brow, nose, lips, ears, crown.
    for i in 0..3 {
        let n = i as f32;
        add(vec3(0.0, 0.7 + n * 1.4, 3.0 - n * 1.6), vec3(19.0 - n * 3.0, 1.4, 8.0), stone * 0.8);
    }
    add(vec3(0.0, 11.4, -0.5), vec3(10.0, 14.0, 7.0), stone);
    add(vec3(0.0, 15.3, 3.2), vec3(10.6, 1.5, 1.6), stone * 1.15);
    add(vec3(0.0, 12.0, 3.7), vec3(2.0, 5.2, 1.7), stone * 1.1);
    add(vec3(0.0, 8.1, 3.3), vec3(5.4, 0.9, 1.1), stone * 1.2);
    add(vec3(0.0, 6.9, 3.2), vec3(4.6, 0.9, 1.0), stone * 1.1);
    for side in [-1.0, 1.0] {
        add(vec3(side * 3.6, 10.4, 3.0), vec3(2.6, 2.2, 1.6), stone * 0.9);
        add(vec3(side * 2.6, 13.0, 3.15), vec3(2.8, 0.45, 1.0), stone * 1.3);
        add(vec3(side * 5.7, 11.5, 0.0), vec3(1.4, 5.0, 2.2), stone);
        add(vec3(side * 4.2, 19.4, -0.5), vec3(1.8, 2.6, 3.0), stone);
    }
    add(vec3(0.0, 19.4, -0.5), vec3(11.6, 2.0, 7.6), stone * 1.1);
    add(vec3(0.0, 21.4, -0.5), vec3(3.0, 3.6, 3.0), stone);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.09), blocks);
    let eyes = [-2.6, 2.6].map(|dx| {
        let by = at(vec3(x + dx, foot + 13.8, z + 3.05), vec3(2.2, 0.8, 0.3));
        thing(by, vec3(1.0, 0.55, 0.08), [PROP, 0.0])
            .glow(3.0)
            .look(Look::Low)
    });
    props.add(KIND.part(), Layer::Bare, mesh::block(0.3), eyes.to_vec());
}

/// Planks, ropes and lanterns across the ravine.
fn bridge(props: &mut Props) {
    let [from, to] = BRIDGE;
    let long = to - from;
    let hang = |x: f32| {
        let t = (x - from) / long;
        -6.0 - 3.4 * 4.0 * t * (1.0 - t)
    };
    let timber = vec3(0.12, 0.07, 0.035);
    let (mut wood, mut lights) = (Vec::new(), Vec::new());
    let planks = (long / 0.75) as u32;
    for i in 0..planks {
        let x = from + i as f32 * 0.75;
        let by = turned(
            vec3(x, hang(x), BRIDGE_Z),
            vec3(0.6, 0.12, 2.0),
            vec3(0.0, (hash(x) - 0.5) * 0.1, (hang(x + 0.4) - hang(x - 0.4)) / 0.8),
        );
        wood.push(thing(by, timber * (0.7 + 0.7 * hash(x * 3.0)), [PROP, 0.0]).look(Look::Wood));
        for z in [BRIDGE_Z - 1.0, BRIDGE_Z + 1.0] {
            let rope = turned(
                vec3(x, hang(x) + 1.3, z),
                vec3(0.8, 0.07, 0.07),
                Vec3::Z * (hang(x + 0.4) - hang(x - 0.4)) / 0.8,
            );
            wood.push(thing(rope, timber, [PROP, 0.0]));
            if i % 3 == 0 {
                let strut = at(vec3(x, hang(x) + 0.65, z), vec3(0.05, 1.3, 0.05));
                wood.push(thing(strut, timber, [PROP, 0.0]));
            }
        }
        if i % 9 == 4 {
            let by = at(vec3(x, hang(x) + 1.05, BRIDGE_Z + 1.05), Vec3::splat(0.34));
            lights.push(
                thing(by, vec3(1.0, 0.5, 0.12), [PROP, 0.0])
                    .glow(5.0)
                    .look(Look::Low),
            );
        }
    }
    for x in [from, to] {
        for z in [BRIDGE_Z - 1.2, BRIDGE_Z + 1.2] {
            let low = height(x, z) - 1.0;
            let by = at(vec3(x, (low - 3.5) / 2.0, z), vec3(0.45, -3.5 - low, 0.45));
            wood.push(thing(by, timber, [PROP, 0.0]).look(Look::Wood));
        }
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.05), wood);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.3), lights);
}

/// From one torch beside the track to the next.
const TORCHES: f32 = 21.0;
const TORCH: Vec2 = vec2(-0.75, -4.3);

fn torches(props: &mut Props) {
    let timber = vec3(0.1, 0.06, 0.03);
    let (mut posts, mut flames) = (Vec::new(), Vec::new());
    for i in 0..(PERIOD / TORCHES) as u32 {
        let x = i as f32 * TORCHES + TORCHES / 2.0;
        let post = at(vec3(x, -1.75, TORCH.y), vec3(0.13, 1.8, 0.13));
        posts.push(thing(post, timber, [PROP, 0.0]).look(Look::Wood));
        let bowl = at(vec3(x, TORCH.x - 0.1, TORCH.y), vec3(0.3, 0.16, 0.3));
        posts.push(thing(bowl, timber * 0.6, [PROP, 0.0]).look(Look::Wood));
        let by = at(vec3(x, TORCH.x - 0.02, TORCH.y), vec3(0.2, 0.42, 0.2));
        flames.push(
            thing(by, vec3(1.0, 0.42, 0.07), [LEAF, hash(x)])
                .glow(4.5)
                .look(Look::Low),
        );
    }
    let flame = mesh::lathe(&[vec2(0.0, 0.0), vec2(0.45, 0.2), vec2(0.25, 0.55), vec2(0.0, 1.0)], 8);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.1), posts);
    props.add(KIND.part(), Layer::Bare, flame, flames);
}

fn birds(props: &mut Props) {
    // Flocks: place along, height, depth.
    let flocks = [
        [20.0, 3.5, -22.0],
        [75.0, 8.0, -48.0],
        [150.0, 1.0, -18.0],
        [205.0, 10.0, -60.0],
        [270.0, 2.5, -24.0],
        [345.0, 7.0, -42.0],
    ];
    let things = (0..42).map(|i| {
        let n = i as f32 * 2.63;
        let [x, y, z] = flocks[i % flocks.len()];
        let place = vec3(
            x + (hash(n) - 0.5) * 13.0,
            y + (hash(n + 1.0) - 0.5) * 3.5,
            z + (hash(n + 2.0) - 0.5) * 8.0,
        );
        let way = if i % 2 == 0 { 0.0 } else { std::f32::consts::PI };
        let by = turned(
            place,
            Vec3::splat(1.0 + 0.6 * hash(n + 3.0)),
            vec3(0.0, way + (hash(n + 4.0) - 0.5), 0.0),
        );
        thing(by, Vec3::ONE, [BIRD, hash(n + 5.0)]).look(Look::Macaw)
    });
    props.add(KIND.part(), Layer::Bare, flora::macaw(), things.collect());
}

/// Streaks of rain: the shader lets them fall and shows as many as it rains.
fn rain(props: &mut Props) {
    let mut streak = Mesh::default();
    let ends = [vec3(-0.5, 0.0, 0.0), vec3(0.5, 0.0, 0.0), vec3(0.0, 1.0, 0.0)]
        .map(|p| streak.corner(p, Vec3::Z, vec2(p.x, p.y)));
    streak.order.extend(ends);
    let things = (0..3600).map(|i| {
        let n = i as f32 * 1.13;
        let z = -3.0 - hash(n).powf(1.4) * 24.0;
        let by = at(vec3(0.0, 0.0, z), vec3(0.011, 0.35 + 0.35 * hash(n + 1.0), 0.011));
        thing(by, vec3(0.5, 0.75, 0.85), [RAIN, hash(n + 2.0)]).seed(hash(n + 3.0)).look(Look::Rain)
    });
    props.add(KIND.part(), Layer::Bare, streak, things.collect());
}

/// Rocks in and by the river and under the falls.
fn boulders(props: &mut Props) {
    let things = (0..260).map(|i| {
        let n = i as f32 * 3.7;
        let (x, z) = if i < 60 {
            let [place, face, wide] = FALLS[i % FALLS.len()];
            (place + (hash(n) - 0.5) * wide * 6.0, face + 5.0 + hash(n + 1.0) * 9.0)
        } else {
            let x = hash(n) * PERIOD;
            (x, river(x) + (hash(n + 1.0) - 0.5) * 13.0)
        };
        let big = 0.5 + 2.8 * hash(n + 2.0).powi(2);
        let by = turned(
            vec3(x, height(x, z).max(RIVER - 1.0), z),
            vec3(big * 1.3, big * 0.8, big),
            Vec3::Y * hash(n + 3.0) * TAU,
        );
        thing(by, vec3(0.07, 0.085, 0.065), [PROP, 0.0])
            .look(Look::Idol)
            .rough(0.6)
    });
    props.add(KIND.part(), Layer::Solid, mesh::boulder(9.0, 8), things.collect());
}

impl World for Jungle {
    fn props(&self, props: &mut Props) {
        trees(props);
        undergrowth(props);
        boulders(props);
        idol(props);
        bridge(props);
        torches(props);
        wonders(props);
        palms(props);
        canopy(props);
        ground(props);
        falls(props);
        birds(props);
        rain(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let low = here.sound.low;
        let loud = smoothstep(0.2, 0.8, here.sound.level);
        // Loud: the rain closes in, the light turns cooler and the mist thickens.
        Mood {
            sun: vec3(1.8, 0.95, 0.33).lerp(vec3(0.8, 0.75, 0.75), loud),
            way: vec3(0.62, 0.55, -0.3),
            beams: 0.12,
            sky: vec3(0.07, 0.17, 0.22) * (1.0 + 0.2 * here.glory),
            ground: vec3(0.03, 0.05, 0.02),
            fog: Fog {
                colour: vec3(0.008, 0.055, 0.085),
                density: 0.0028 + 0.0035 * loud + 0.0015 * low,
                height: 38.0,
            },
            glow: vec3(0.09, 0.13, 0.05) * (1.0 + 0.4 * here.glory),
            spill: 0.04,
        }
    }

    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let flame = kelvin(2000.0);
        let bass = here.sound.low;
        for x in here.every(TORCHES / 2.0, TORCHES, 4) {
            let hit = here.sound.onset[0]
                * if here.takes_turn((here.along(x) / TORCHES).floor()) {
                    1.0
                } else {
                    -0.6
                };
            let far = 1.0 - smoothstep(28.0, 40.0, x.abs());
            let much = weight(x) * far * (9.0 + 2.0 * bass + 0.8 * hit);
            let place = vec3(x, TORCH.x + 0.25, TORCH.y);
            lamps.push(Lamp::bulb(place, 12.0, flame * much).halo(0.1 + 0.03 * bass));
        }
        // What the toadstools and eyes throw on the stone head.
        let x = here.nearest(IDOL.x);
        let much = weight(x.clamp(-200.0, 200.0)) * (220.0 + 60.0 * bass);
        let place = vec3(x, -6.0, IDOL.y + 11.0);
        lamps.push(Lamp::bulb(place, 26.0, vec3(0.75, 0.6, 0.32) * much));
    }
}
