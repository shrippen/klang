//! Coast in the morning (draft, #166): the track halfway up above the sea, capes and bays,
//! marram grass, stacks in the surf, a fishing village, a lighthouse, gulls.
//!
//! ```text
//!   seen from above, one PERIOD along x           seen along the track
//!          sea        _cape_                      eye o   grass
//!   ~~~~~~~~~~~~~~~~~/      \~~~~~~                 ----\_____
//!   ____  bay  ___  /        \  ___  shore(x)                 \__ cliff
//!   ====================train======                    sea ~~~~~\~~~~ (SEA)
//! ```
//!
//! `shore` is told twice: here for the land, in `coast.wgsl` for spray and foam.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use super::build::{Look, Looks, along, at, turned};
use super::world::{Here, Kind, Mood, PERIOD, World};
use crate::light::{Fog, Lamp, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props, Thing};
use crate::shape;

pub struct Coast;

const KIND: Kind = Kind::Coast;
/// The sea's level below the train.
pub const SEA: f32 = -28.0;
/// The ground by the track.
const LEDGE: f32 = -2.05;
/// Capes: place along the track, how far they reach out, how wide.
const CAPES: [[f32; 3]; 2] = [[62.0, 58.0, 17.0], [268.0, 96.0, 24.0]];
const PIECE: f32 = 30.0;
const FARTHEST: f32 = 205.0;
const ROWS: u32 = 190;
/// Where the fishing village lies along the track.
const VILLAGE: f32 = 168.0;

/// The three mornings proposed. Draft only: chosen by `KLANG_COAST`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dawn {
    Golden,
    Pastel,
    Clear,
}

impl Dawn {
    pub fn chosen() -> Self {
        match std::env::var("KLANG_COAST").as_deref() {
            Ok("pastel") => Self::Pastel,
            Ok("klar") => Self::Clear,
            _ => Self::Golden,
        }
    }
}

/// Metres to the shorter side round the period.
fn apart(a: f32, b: f32) -> f32 {
    (a - b + PERIOD / 2.0).rem_euclid(PERIOD) - PERIOD / 2.0
}

/// How much of a cape stretching `wide` from `place` is at `x`, 0..1.
fn headland(x: f32, place: f32, wide: f32) -> f32 {
    (-(apart(x, place) / wide).powi(4)).exp()
}

/// Where the sea meets the land, z below 0.
fn shore(x: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let ragged = 9.0 * (3.0 * turn + 1.0).sin()
        + 5.0 * (7.0 * turn).sin()
        + 2.5 * (17.0 * turn + 2.0).sin()
        + 3.5 * (41.0 * turn).sin();
    let capes: f32 = CAPES
        .iter()
        .map(|[place, reach, wide]| reach * headland(x, *place, *wide))
        .sum();
    -68.0 + ragged - capes - 44.0 * headland(x, VILLAGE, 36.0)
}

/// Noise that repeats with the period.
fn rugged(x: f32, z: f32, long: f32) -> f32 {
    let turn = x * TAU / PERIOD;
    let radius = PERIOD / TAU / long;
    mesh::fbm(vec3(turn.cos() * radius, turn.sin() * radius, z / long))
}

/// How much of a sandy bay is at `x`, 0..1.
fn beach(x: f32) -> f32 {
    1.0 - smoothstep(20.0, 45.0, apart(x, VILLAGE).abs())
}

/// The track runs along the top of a drop; below it a rocky shelf, out of which the capes
/// rise.
fn height(x: f32, z: f32) -> f32 {
    let inland = z - shore(x) + (rugged(x, z, 7.0) - 0.5) * 17.0;
    if inland < 0.0 {
        return SEA - (-inland * 0.45).min(6.0) + (rugged(x, z, 3.0) - 0.62) * 2.2;
    }
    let cape = CAPES
        .iter()
        .map(|[place, _, wide]| headland(x, *place, *wide * 1.15))
        .sum::<f32>()
        .min(1.0);
    let sandy = beach(x);
    let shelf = -23.0 - 3.6 * sandy + (rugged(x, z, 9.0) - 0.5) * 6.0 * (1.0 - sandy);
    // Crags and saddles out on the capes, never up to the eye.
    let crag = (rugged(x, z, 11.0) - 0.45).max(0.0) * 22.0;
    let crest = ((rugged(x, z, 34.0) - 0.5) * 14.0 + crag).min(6.0);
    let ridge = -13.5 + crest * smoothstep(20.0, 55.0, -z);
    let edge = smoothstep(7.5, 21.0, -z + (rugged(x, z, 4.0) - 0.5) * 6.0);
    let top = LEDGE + (shelf + (ridge - shelf) * cape - LEDGE) * edge
        + (rugged(x, z, 5.0) - 0.5) * 2.0 * edge;
    // Ledges: the cliff comes up from the water in steps.
    let steep = smoothstep(0.5, 4.0, inland) * 0.55 + smoothstep(6.5, 9.5, inland) * 0.45;
    let cliff = SEA + 0.6 + (top - SEA - 0.6) * steep + (rugged(x, z, 2.2) - 0.5) * 2.0;
    let flat = (SEA + 0.15 + inland * 0.1).min(top);
    let ground = cliff + (flat - cliff) * sandy * (1.0 - cape);
    // Under the track it is level.
    ground + (LEDGE - ground) * (1.0 - smoothstep(3.0, 6.0, -z))
}

/// Where a place of the grid stands: shaken aside, so the rock does not show its rows.
fn placed(x: f32, z: f32) -> Vec3 {
    let shake = smoothstep(6.0, 14.0, -z) * 0.9;
    let to = vec2(
        x + (rugged(x, z, 1.7) - 0.5) * shake * 2.0,
        z + (rugged(x + 91.0, z, 1.9) - 0.5) * shake * 3.0,
    );
    vec3(to.x, height(to.x, to.y), to.y)
}

fn land_piece(from: f32) -> Mesh {
    let wide = PIECE as u32;
    let depth = |row: u32| 1.0 - (FARTHEST + 1.0) * (row as f32 / ROWS as f32).powf(1.25);
    let mut piece = Mesh::default();
    for row in 0..=ROWS {
        let z = depth(row);
        for i in 0..=wide {
            let x = from + i as f32;
            let at = placed(x, z);
            let across = placed(x + 0.7, z) - placed(x - 0.7, z);
            let back = placed(x, z - 0.7) - placed(x, z + 0.7);
            let normal = across.cross(back).normalize_or(Vec3::Y);
            piece.corner(at, normal, vec2(x, z));
        }
    }
    mesh::grid(&mut piece, 0, wide + 1, ROWS + 1);
    for corner in &mut piece.corners {
        corner.hub = vec3(from + PIECE / 2.0, 0.0, 0.0);
    }
    // `grid` winds for one side; the land is seen from above.
    let first = &piece.order[..3];
    let [a, b, c] = [first[0], first[1], first[2]].map(|i| piece.corners[i as usize].at);
    if (b - a).cross(c - a).y < 0.0 {
        piece.order.chunks_mut(3).for_each(|t| t.swap(1, 2));
    }
    piece
}

fn land(props: &mut Props) {
    for i in 0..(PERIOD / PIECE) as u32 {
        let thing = along(KIND, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [0.0; 2])
            .rough(0.9)
            .look(Look::Cliff);
        props.add(KIND.part(), Layer::Solid, land_piece(i as f32 * PIECE), vec![thing]);
    }
}

/// Rocks in the surf.
fn stacks(props: &mut Props) {
    let things = (0..150).map(|i| {
        let n = i as f32;
        let x = hash(n) * PERIOD;
        let big = 0.8 + 6.0 * hash(n + 1.0).powi(3);
        let z = shore(x) - 1.0 - hash(n + 2.0).powi(2) * 16.0;
        let tall = big * (0.6 + 1.2 * hash(n + 3.0));
        let place = vec3(x, SEA + tall * 0.12, z);
        let turn = vec3(hash(n + 4.0) - 0.5, hash(n + 5.0) * TAU, hash(n + 6.0) - 0.5);
        let by = turned(place, vec3(big, tall, big * 0.8), turn * vec3(0.5, 1.0, 0.5));
        along(KIND, by, Vec3::ONE, [0.0; 2]).rough(0.85).look(Look::Cliff)
    });
    let rock = mesh::boulder(3.0, 16);
    props.add(KIND.part(), Layer::Solid, rock, things.collect());
}

/// A tuft of marram: thin blades that bend over.
fn tuft() -> Mesh {
    const BLADES: u32 = 34;
    const JOINTS: u32 = 4;
    let mut tuft = Mesh::default();
    for blade in 0..BLADES {
        let n = blade as f32 * 3.7;
        let way = hash(n) * TAU;
        let out = vec3(way.cos(), 0.0, way.sin());
        let side = vec3(-out.z, 0.0, out.x);
        let foot = out * hash(n + 1.0) * 0.16;
        let tall = 0.55 + 0.45 * hash(n + 2.0);
        let lean = 0.1 + 0.55 * hash(n + 3.0).powi(2);
        let first = tuft.corners.len() as u32;
        for joint in 0..=JOINTS {
            let up = joint as f32 / JOINTS as f32;
            let at = foot + out * lean * up * up + Vec3::Y * tall * (up - 0.25 * lean * up * up);
            let half = side * 0.007 * (1.0 - up * 0.92);
            let normal = (out + Vec3::Y * 0.5).normalize();
            tuft.corner(at - half, normal, vec2(0.0, up));
            tuft.corner(at + half, normal, vec2(1.0, up));
        }
        for joint in 0..JOINTS {
            let a = first + joint * 2;
            // Both faces: a blade is seen from either side.
            tuft.order.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            tuft.order.extend([a, a + 3, a + 1, a, a + 2, a + 3]);
        }
    }
    tuft
}

fn grass(props: &mut Props) {
    let things = (0..40000).filter_map(|i| {
        let n = i as f32 * 1.31;
        let x = hash(n) * PERIOD;
        // Thick near the track, sparse farther out.
        let z = -3.6 - hash(n + 1.0).powi(2) * 90.0;
        let dry = rugged(x, z, 4.0);
        if dry < 0.41 || z - shore(x) < 9.0 || beach(x) > 0.5 && z < -12.0 {
            return None;
        }
        let ground = height(x, z);
        if (ground - height(x, z - 1.0)).abs() > 1.3 || (ground < -17.0 && z > -24.0) {
            return None;
        }
        let size = 0.65 + 0.85 * hash(n + 2.0) * smoothstep(0.45, 0.7, dry);
        let tint = vec3(0.30, 0.30, 0.10).lerp(vec3(0.55, 0.42, 0.17), hash(n + 3.0));
        let by = turned(vec3(x, ground - 0.05, z), Vec3::splat(size), Vec3::Y * hash(n + 4.0) * TAU);
        Some(along(KIND, by, tint, [1.0, hash(n + 5.0)]).look(Look::Blade))
    });
    let things: Vec<Thing> = things.collect();
    props.add(KIND.part(), Layer::Bare, tuft(), things);
}

/// The wooden fence at the edge of the track.
fn fence(props: &mut Props) {
    const STEP: f32 = 2.8;
    let mut bay = Mesh::default();
    let bar = mesh::block(0.12);
    bay.join(&bar, at(vec3(0.0, 0.42, 0.0), vec3(0.11, 0.95, 0.11)), Vec3::ONE);
    for y in [0.72, 0.42] {
        bay.join(&bar, at(vec3(STEP / 2.0, y, 0.0), vec3(STEP, 0.06, 0.04)), Vec3::ONE);
    }
    let things = (0..(PERIOD / STEP) as u32).map(|i| {
        let x = i as f32 * STEP;
        let by = turned(vec3(x, -2.25, -5.4), Vec3::ONE, Vec3::Z * (hash(x) - 0.5) * 0.04);
        along(KIND, by, vec3(0.2, 0.14, 0.09), [0.0; 2]).rough(0.8)
    });
    props.add(KIND.part(), Layer::Solid, bay, things.collect());
}

/// Body and two wings, its beak along +x; the wings reach along z.
fn gull() -> Mesh {
    let mut bird = Mesh::default();
    bird.join(&mesh::ball(8), at(Vec3::ZERO, vec3(0.55, 0.15, 0.15)), Vec3::ONE);
    bird.join(
        &mesh::ball(6),
        at(vec3(0.27, 0.04, 0.0), vec3(0.14, 0.11, 0.11)),
        Vec3::ONE,
    );
    const SPANS: u32 = 6;
    for side in [-1.0, 1.0] {
        let first = bird.corners.len() as u32;
        for i in 0..=SPANS {
            let out = i as f32 / SPANS as f32;
            // Swept back and narrowing towards the tip, arched at the wrist.
            let front = 0.11 - 0.2 * out * out;
            let back = -0.12 - 0.1 * out * out + 0.1 * out * out * out;
            let y = 0.11 * (out * PI).sin();
            let paint = if out > 0.8 { Vec3::splat(0.08) } else { Vec3::splat(1.0 - 0.45 * out) };
            for x in [front, back] {
                let n = bird.corner(vec3(x, y, side * out * 0.75), Vec3::Y, vec2(out, x));
                bird.corners[n as usize].paint = paint;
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

fn gulls(props: &mut Props) {
    // Flocks of a few: place along, height, depth.
    let flocks = [
        [8.0, 0.2, -19.0],
        [20.0, -9.0, -58.0],
        [96.0, -2.5, -24.0],
        [150.0, -13.0, -80.0],
        [205.0, 0.8, -28.0],
        [300.0, -6.0, -34.0],
        [372.0, 0.8, -62.0],
    ];
    let things = (0..56).map(|i| {
        let n = i as f32 * 2.13;
        let [x, y, z] = flocks[i % flocks.len()];
        let place = vec3(
            x + (hash(n) - 0.5) * 24.0,
            y + (hash(n + 1.0) - 0.5) * 5.0,
            z + (hash(n + 2.0) - 0.5) * 16.0,
        );
        let way = if hash(n + 3.0) > 0.35 { 0.0 } else { PI };
        let by = turned(
            place,
            Vec3::splat(1.3 + 0.7 * hash(n + 4.0)),
            vec3(0.0, way + (hash(n + 5.0) - 0.5) * 1.2, 0.0),
        );
        along(KIND, by, vec3(0.8, 0.8, 0.82), [2.0, hash(n + 6.0)]).look(Look::Gull)
    });
    props.add(KIND.part(), Layer::Bare, gull(), things.collect());
}

fn roof_mesh() -> Mesh {
    shape::push(&[vec2(-0.56, 0.0), vec2(0.56, 0.0), vec2(0.0, 0.5)], 1.12)
}

/// Houses round the bay, their lit windows, a jetty.
fn village(props: &mut Props) {
    let (mut walls, mut roofs, mut panes) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..40 {
        let n = i as f32 * 5.7;
        let x = VILLAGE + (hash(n) - 0.5) * 66.0;
        let z = shore(x) + 4.0 + hash(n + 1.0) * 30.0;
        let ground = height(x, z);
        let size = vec3(4.2 + 3.0 * hash(n + 2.0), 3.2 + 2.0 * hash(n + 3.0), 3.8);
        let tints = [vec3(0.75, 0.72, 0.66), vec3(0.45, 0.10, 0.07), vec3(0.62, 0.40, 0.14), vec3(0.14, 0.24, 0.34)];
        let tint = tints[(hash(n + 4.0) * 3.99) as usize];
        let turn = Vec3::Y * (hash(n + 5.0) - 0.5) * 0.7;
        let middle = vec3(x, ground + size.y / 2.0 - 0.2, z);
        walls.push(along(KIND, turned(middle, size, turn), tint, [0.0; 2]).rough(0.8));
        let on = vec3(x, ground + size.y - 0.22, z);
        let roof = turned(on, vec3(size.x, size.y * 0.9, size.z), turn);
        roofs.push(along(KIND, roof, vec3(0.11, 0.045, 0.035), [0.0; 2]).rough(0.7));
        for w in 0..2 {
            let off = vec3((w as f32 - 0.5) * size.x * 0.45, -0.1, size.z / 2.0 + 0.03);
            let place = middle + glam::Quat::from_rotation_y(turn.y) * off;
            if hash(n + 6.0 + w as f32) < 0.3 {
                continue;
            }
            let by = turned(place, vec3(0.75, 0.95, 0.06), turn);
            panes.push(along(KIND, by, vec3(1.0, 0.55, 0.18), [0.0; 2]).glow(3.4).seed(hash(n + 8.0 + w as f32)).look(Look::Window));
        }
    }
    // The jetty runs out into the bay.
    let from = shore(VILLAGE) + 4.0;
    let deck = at(vec3(VILLAGE + 6.0, SEA + 0.7, from - 13.0), vec3(2.2, 0.25, 30.0));
    walls.push(along(KIND, deck, vec3(0.16, 0.11, 0.07), [0.0; 2]));
    for i in 0..6 {
        let n = i as f32;
        let x = VILLAGE + 6.0 + if i % 2 == 0 { -4.0 } else { 4.5 } + (hash(n) - 0.5) * 3.0;
        let z = from - 6.0 - n * 3.6;
        let by = turned(vec3(x, SEA + 0.25, z), vec3(1.6, 0.8, 4.2), Vec3::Y * (hash(n + 9.0) - 0.5));
        walls.push(along(KIND, by, vec3(0.7, 0.68, 0.62), [0.0; 2]));
        let mast = at(vec3(x, SEA + 2.6, z), vec3(0.08, 4.6, 0.08));
        walls.push(along(KIND, mast, vec3(0.1, 0.07, 0.05), [0.0; 2]));
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.02), walls);
    props.add(KIND.part(), Layer::Solid, roof_mesh(), roofs);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.05), panes);
}

/// On the tip of the farther cape.
fn lighthouse(props: &mut Props) {
    let [place, reach, _] = CAPES[1];
    let z = shore(place) + 14.0;
    let ground = height(place, z);
    debug_assert!(reach > 0.0);
    let ring = |points: &[(f32, f32)]| {
        mesh::lathe(&points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(), 24)
    };
    let tower = ring(&[(0.0, 0.0), (2.4, 0.0), (1.6, 14.0), (0.0, 14.0)]);
    let band = ring(&[(0.0, 5.0), (2.14, 5.0), (1.92, 8.2), (0.0, 8.2)]);
    let gallery = ring(&[(0.0, 14.0), (2.3, 14.0), (2.3, 14.5), (0.0, 14.5)]);
    let cap = ring(&[(0.0, 16.6), (1.5, 16.6), (0.0, 18.2)]);
    let foot = at(vec3(place, ground - 0.5, z), Vec3::ONE);
    let white = vec3(0.8, 0.77, 0.72);
    let red = vec3(0.45, 0.05, 0.035);
    for (mesh, tint) in [(tower, white), (band, red), (gallery, red * 0.5), (cap, red)] {
        let thing = along(KIND, foot, tint, [0.0; 2]).rough(0.6);
        // The lathe's hub is the tower's own place.
        props.add(KIND.part(), Layer::Solid, mesh, vec![thing]);
    }
    let lamp = at(vec3(place, ground + 15.0, z), vec3(1.7, 2.0, 1.7));
    let lamp = along(KIND, lamp, vec3(1.0, 0.78, 0.4), [0.0; 2]).glow(5.0).look(Look::Mid);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.3), vec![lamp]);
}

impl World for Coast {
    fn props(&self, props: &mut Props) {
        land(props);
        stacks(props);
        grass(props);
        fence(props);
        gulls(props);
        village(props);
        lighthouse(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let swell = here.sound.swell;
        let morning = |sun: Vec3, way: Vec3, sky: Vec3, ground: Vec3, haze: Vec3, density: f32| Mood {
            sun,
            way,
            beams: 0.06,
            sky,
            ground,
            fog: Fog {
                colour: haze,
                density,
                height: 40.0,
            },
            glow: sun.normalize_or_zero() * (0.22 + 0.08 * swell),
            spill: 0.0,
        };
        match Dawn::chosen() {
            Dawn::Golden => morning(
                vec3(3.8, 1.7, 0.55),
                vec3(0.36, 0.11, -0.92),
                vec3(0.17, 0.2, 0.36),
                vec3(0.13, 0.08, 0.05),
                vec3(0.36, 0.19, 0.16),
                0.0012,
            ),
            Dawn::Pastel => morning(
                vec3(0.85, 0.45, 0.48),
                vec3(0.45, 0.1, -0.89),
                vec3(0.34, 0.27, 0.52),
                vec3(0.14, 0.1, 0.13),
                vec3(0.27, 0.18, 0.34),
                0.0026,
            ),
            Dawn::Clear => morning(
                vec3(4.2, 3.6, 2.8),
                vec3(0.62, 0.36, -0.70),
                vec3(0.42, 0.58, 0.95),
                vec3(0.22, 0.2, 0.16),
                vec3(0.50, 0.64, 0.82),
                0.0007,
            ),
        }
    }

    fn lamps(&self, _: &Here, _: &dyn Fn(f32) -> f32, _: &mut Vec<Lamp>) {}
}

/// The sea, in every world: the others stand above it or around it.
pub fn sea() -> [crate::scene::Water; 1] {
    [crate::scene::Water {
        at: vec3(0.0, SEA, -460.0),
        half: Vec2::new(900.0, 448.0),
    }]
}
