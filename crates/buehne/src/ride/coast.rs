//! Coast in the morning (#166): the track halfway up above the sea, capes and bays,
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
use super::city::STREET;
use super::track::STRETCHES;
use super::world::{Dawn, Here, Kind, Mood, PERIOD, World, layer};
use crate::air::{Haze, Mist};
use crate::light::{Lamp, smoothstep};
use crate::mesh::{self, Mesh, hash};
use crate::props::{Layer, Props};
use crate::shape;

pub struct Coast;

const KIND: Kind = Kind::Coast;
/// The sea's level below the train.
pub const SEA: f32 = -28.0;
/// The ground by the track.
const LEDGE: f32 = -2.05;
/// Capes: place along the track, how far they reach out, how wide.
pub(super) const CAPES: [[f32; 3]; 2] = [[62.0, 58.0, 17.0], [268.0, 96.0, 24.0]];
const PIECE: f32 = 30.0;
const FARTHEST: f32 = 205.0;
const ROWS: u32 = 190;
/// Where the fishing village lies along the track.
pub(super) const VILLAGE: f32 = 168.0;
/// How far the village's bay reaches in beyond the shore's line, and how wide it is.
pub(super) const BAY: f32 = 70.0;
pub(super) const BAY_WIDE: f32 = 40.0;
/// Half a grass blade's width at its foot, and how much of it is gone at the tip.
pub(super) const BLADE_HALF: f32 = 0.007;
pub(super) const BLADE_TAPER: f32 = 0.92;
/// How far out the shore's line lies where nothing moves it.
pub(super) const SHORE: f32 = -68.0;

/// The light of a morning (`Dawn`), as it falls on things; its sky is in `coast.wgsl`.
#[derive(Clone, Copy)]
struct Morning {
    sun: Vec3,
    way: Vec3,
    sky: Vec3,
    ground: Vec3,
    haze: Vec3,
    thick: f32,
    /// How far the air round the sun shines.
    shine: f32,
}

/// In `Dawn`'s order.
const MORNINGS: [Morning; Dawn::COUNT] = [
    Morning {
        sun: vec3(3.8, 1.7, 0.55),
        way: vec3(0.36, 0.11, -0.92),
        sky: vec3(0.17, 0.2, 0.36),
        ground: vec3(0.13, 0.08, 0.05),
        haze: vec3(0.36, 0.19, 0.16),
        thick: 0.0012,
        shine: 0.22,
    },
    Morning {
        sun: vec3(0.85, 0.45, 0.48),
        way: vec3(0.45, 0.1, -0.89),
        sky: vec3(0.34, 0.27, 0.52),
        ground: vec3(0.14, 0.1, 0.13),
        haze: vec3(0.27, 0.18, 0.34),
        thick: 0.0026,
        shine: 0.22,
    },
    Morning {
        sun: vec3(3.0, 2.6, 2.0),
        way: vec3(0.62, 0.36, -0.70),
        sky: vec3(0.42, 0.58, 0.95),
        ground: vec3(0.22, 0.2, 0.16),
        haze: vec3(0.36, 0.50, 0.74),
        thick: 0.0005,
        shine: 0.07,
    },
];

/// `home.z` of what lies on the ground: it sinks with it, place by place.
const GROUNDED: f32 = -1.0;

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
    SHORE + ragged - capes - BAY * headland(x, VILLAGE, BAY_WIDE)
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
    let shelf = -23.0 - 1.5 * sandy + (rugged(x, z, 9.0) - 0.5) * 6.0 * (1.0 - sandy);
    // Crags and saddles out on the capes, never up to the eye.
    let crag = (rugged(x, z, 11.0) - 0.45).max(0.0) * 22.0;
    let crest = ((rugged(x, z, 34.0) - 0.5) * 14.0 + crag).min(6.0);
    let ridge = -13.5 + crest * smoothstep(20.0, 55.0, -z);
    let edge = smoothstep(
        7.5 - 1.5 * sandy,
        21.0 - 11.0 * sandy,
        -z + (rugged(x, z, 4.0) - 0.5) * 6.0 * (1.0 - 0.7 * sandy),
    );
    let top = LEDGE
        + (shelf + (ridge - shelf) * cape - LEDGE) * edge
        + (rugged(x, z, 5.0) - 0.5) * 2.0 * edge;
    // Ledges: the cliff comes up from the water in steps.
    let steep = smoothstep(0.5, 4.0, inland) * 0.55 + smoothstep(6.5, 9.5, inland) * 0.45;
    let cliff = SEA + 0.6 + (top - SEA - 0.6) * steep + (rugged(x, z, 2.2) - 0.5) * 2.0;
    let flat = (SEA + 0.3 + inland * 0.14).min(top);
    // Not by the track: there the drop is the same everywhere.
    let low = sandy * (1.0 - cape) * smoothstep(8.0, 18.0, -z);
    let ground = cliff + (flat - cliff) * low;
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
    // A piece asks for much noise and nothing of the others: each on its own thread, or the
    // ride takes a second longer to come up.
    let pieces: Vec<Mesh> = std::thread::scope(|scope| {
        let made: Vec<_> = (0..(PERIOD / PIECE) as u32)
            .map(|i| scope.spawn(move || land_piece(i as f32 * PIECE)))
            .collect();
        made.into_iter()
            .map(|piece| {
                piece
                    .join()
                    .unwrap_or_else(|why| std::panic::resume_unwind(why))
            })
            .collect()
    });

    for piece in pieces {
        let thing = along(KIND, at(Vec3::ZERO, Vec3::ONE), Vec3::ONE, [GROUNDED, 0.0])
            .rough(0.9)
            .look(Look::Cliff);
        props.add(KIND.part(), Layer::Solid, piece, vec![thing]);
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
        let turn = vec3(
            hash(n + 4.0) - 0.5,
            hash(n + 5.0) * TAU,
            hash(n + 6.0) - 0.5,
        );
        let by = turned(
            place,
            vec3(big, tall, big * 0.8),
            turn * vec3(0.5, 1.0, 0.5),
        );
        along(KIND, by, Vec3::ONE, [0.0; 2])
            .rough(0.85)
            .look(Look::Cliff)
    });
    let rock = mesh::boulder(3.0, 16);
    props.add(KIND.part(), Layer::Solid, rock, things.collect());
}

/// Farther from the track than this a blade's curve is too small to tell two joints from four.
const FAR_GRASS: f32 = -16.0;

/// A tuft of marram: thin blades that bend over, each in `joints` pieces.
fn tuft(joints: u32) -> Mesh {
    const BLADES: u32 = 34;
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
        for joint in 0..=joints {
            let up = joint as f32 / joints as f32;
            let at = foot + out * lean * up * up + Vec3::Y * tall * (up - 0.25 * lean * up * up);
            let half = side * BLADE_HALF * (1.0 - up * BLADE_TAPER);
            let normal = (out + Vec3::Y * 0.5).normalize();
            tuft.corner(at - half, normal, vec2(0.0, up));
            tuft.corner(at + half, normal, vec2(1.0, up));
        }
        for joint in 0..joints {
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
        let by = turned(
            vec3(x, ground - 0.05, z),
            Vec3::splat(size),
            Vec3::Y * hash(n + 4.0) * TAU,
        );
        let thing = along(KIND, by, tint, [1.0, hash(n + 5.0)]).look(Look::Blade);
        Some((z, thing))
    });
    let (close, far): (Vec<_>, Vec<_>) = things.partition(|(z, _)| *z > FAR_GRASS);
    for (things, joints) in [(close, 4), (far, 2)] {
        let things = things.into_iter().map(|(_, thing)| thing).collect();
        let tufts = props.add(KIND.part(), Layer::Unmirrored, tuft(joints), things);
        props.sift(tufts);
    }
}

/// Where along the track a wooden fence runs: from, bays.
const FENCES: [[f32; 2]; 4] = [[8.0, 9.0], [96.0, 8.0], [232.0, 10.0], [318.0, 7.0]];

/// The fence at the edge of the track.
fn fence(props: &mut Props) {
    const STEP: f32 = 2.8;
    const LINE: f32 = -5.4;
    let bar = mesh::block(0.12);
    let mut post = Mesh::default();
    post.join(
        &bar,
        at(vec3(0.0, 0.3, 0.0), vec3(0.1, 0.72, 0.1)),
        Vec3::ONE,
    );
    let mut bay = post.clone();
    for y in [0.54, 0.28] {
        bay.join(
            &bar,
            at(vec3(STEP / 2.0, y, 0.0), vec3(STEP, 0.05, 0.035)),
            Vec3::ONE,
        );
    }
    let stand = |x: f32| {
        let by = turned(
            vec3(x, height(x, LINE) - 0.12, LINE),
            Vec3::ONE,
            Vec3::Z * (hash(x) - 0.5) * 0.04,
        );
        along(KIND, by, vec3(0.2, 0.14, 0.09), [GROUNDED, 0.0]).rough(0.8)
    };
    let bays = FENCES
        .iter()
        .flat_map(|[from, bays]| (0..*bays as u32).map(move |i| stand(from + i as f32 * STEP)));
    props.add(KIND.part(), Layer::Solid, bay, bays.collect());
    let ends = FENCES.map(|[from, bays]| stand(from + bays * STEP));
    props.add(KIND.part(), Layer::Solid, post, ends.to_vec());
}

/// Where the city ends at the sea: a wall down into the water and a rail on its edge, one
/// of each for every border of the ride. The shader moves them to the border.
fn quay(props: &mut Props) {
    /// How far the wall reaches out over the sea's side of the border.
    const WIDE: f32 = 4.0;
    const FROM: f32 = -6.0;
    const TO: f32 = -130.0;
    const POSTS: u32 = 42;
    let deep = STREET - SEA + 1.0;
    let (mut walls, mut rails) = (Vec::new(), Vec::new());
    for border in 0..STRETCHES - 1 {
        // `more`: which of the shader's things, see `coast_bend`.
        let thing = |place: Vec3, size: Vec3, tint: Vec3| {
            along(KIND, at(place, size), tint, [3.0 + border as f32, 0.0]).rough(0.8)
        };
        let middle = (FROM + TO) / 2.0;
        walls.push(thing(
            vec3(WIDE / 2.0, STREET - deep / 2.0, middle),
            vec3(WIDE, deep, FROM - TO),
            vec3(0.11, 0.095, 0.085),
        ));
        walls.push(thing(
            vec3(WIDE - 0.2, STREET + 0.1, middle),
            vec3(0.5, 0.25, FROM - TO),
            vec3(0.3, 0.27, 0.23),
        ));
        let white = vec3(0.6, 0.58, 0.52);
        for y in [1.3, 0.75] {
            rails.push(thing(
                vec3(WIDE - 0.2, STREET + y, middle),
                vec3(0.09, 0.09, FROM - TO),
                white,
            ));
        }
        for i in 0..POSTS {
            let z = FROM + (TO - FROM) * i as f32 / (POSTS - 1) as f32;
            rails.push(thing(
                vec3(WIDE - 0.2, STREET + 0.7, z),
                vec3(0.12, 1.3, 0.12),
                white,
            ));
        }
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.004), walls);
    props.add(KIND.part(), Layer::Solid, mesh::block(0.05), rails);
}

/// Body and two wings, its beak along +x; the wings reach along z.
fn gull() -> Mesh {
    let mut bird = Mesh::default();
    bird.join(
        &mesh::ball(8),
        at(Vec3::ZERO, vec3(0.55, 0.15, 0.15)),
        Vec3::ONE,
    );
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
            let paint = if out > 0.8 {
                Vec3::splat(0.08)
            } else {
                Vec3::splat(1.0 - 0.45 * out)
            };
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
    // One place for `bend`, or the parts sink each by itself.
    for corner in &mut bird.corners {
        corner.hub = Vec3::ZERO;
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
        let x = VILLAGE + (hash(n) - 0.5) * 60.0;
        let z = shore(x) + 6.0 + hash(n + 1.0) * 26.0;
        let ground = height(x, z);
        let size = vec3(3.0 + 2.0 * hash(n + 2.0), 2.3 + 1.4 * hash(n + 3.0), 2.8);
        let tints = [
            vec3(0.75, 0.72, 0.66),
            vec3(0.45, 0.10, 0.07),
            vec3(0.62, 0.40, 0.14),
            vec3(0.14, 0.24, 0.34),
        ];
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
            let by = turned(place, vec3(0.55, 0.7, 0.06), turn);
            // `home.w`: metres beside its house's middle, where it sinks with the house.
            panes.push(
                along(KIND, by, vec3(1.0, 0.55, 0.18), [0.0, place.x - x])
                    .glow(3.4)
                    .seed(hash(n + 8.0 + w as f32))
                    .look(Look::Window),
            );
        }
    }
    // The jetty runs out into the bay.
    let from = shore(VILLAGE) + 4.0;
    let deck = at(
        vec3(VILLAGE + 6.0, SEA + 0.7, from - 13.0),
        vec3(1.6, 0.25, 26.0),
    );
    walls.push(along(KIND, deck, vec3(0.16, 0.11, 0.07), [0.0; 2]));
    for i in 0..6 {
        let n = i as f32;
        let x = VILLAGE + 6.0 + if i % 2 == 0 { -4.0 } else { 4.5 } + (hash(n) - 0.5) * 3.0;
        let z = from - 6.0 - n * 3.6;
        let by = turned(
            vec3(x, SEA + 0.25, z),
            vec3(1.6, 0.8, 4.2),
            Vec3::Y * (hash(n + 9.0) - 0.5),
        );
        walls.push(along(KIND, by, vec3(0.7, 0.68, 0.62), [0.0; 2]));
        let mast = at(vec3(x, SEA + 2.6, z), vec3(0.08, 4.6, 0.08));
        walls.push(along(KIND, mast, vec3(0.1, 0.07, 0.05), [0.0; 2]));
    }
    props.add(KIND.part(), Layer::Solid, mesh::block(0.02), walls);
    props.add(KIND.part(), Layer::Solid, roof_mesh(), roofs);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.05), panes);
}

/// Metres of the lighthouse's lantern over its ground.
const LANTERN: f32 = 15.0;
/// What its lamp throws, and how far.
const GLOW: Vec3 = vec3(220.0, 165.0, 90.0);
const GLOW_REACH: f32 = 45.0;

/// On the tip of the farther cape.
fn lighthouse(props: &mut Props) {
    let [place, _, _] = CAPES[1];
    let z = shore(place) + 14.0;
    let ground = height(place, z);
    let ring = |points: &[(f32, f32)]| {
        mesh::lathe(
            &points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>(),
            24,
        )
    };
    let tower = ring(&[(0.0, 0.0), (2.4, 0.0), (1.6, 14.0), (0.0, 14.0)]);
    let band = ring(&[(0.0, 5.0), (2.14, 5.0), (1.92, 8.2), (0.0, 8.2)]);
    let gallery = ring(&[(0.0, 14.0), (2.3, 14.0), (2.3, 14.5), (0.0, 14.5)]);
    let cap = ring(&[(0.0, 16.6), (1.5, 16.6), (0.0, 18.2)]);
    let foot = at(vec3(place, ground - 0.5, z), Vec3::ONE);
    let white = vec3(0.8, 0.77, 0.72);
    let red = vec3(0.45, 0.05, 0.035);
    for (mesh, tint) in [
        (tower, white),
        (band, red),
        (gallery, red * 0.5),
        (cap, red),
    ] {
        let thing = along(KIND, foot, tint, [0.0; 2]).rough(0.6);
        // The lathe's hub is the tower's own place.
        props.add(KIND.part(), Layer::Solid, mesh, vec![thing]);
    }
    let lamp = at(vec3(place, ground + LANTERN, z), vec3(1.7, 2.0, 1.7));
    let lamp = along(KIND, lamp, vec3(1.0, 0.78, 0.4), [0.0; 2])
        .glow(5.0)
        .look(Look::Mid);
    props.add(KIND.part(), Layer::Bare, mesh::block(0.3), vec![lamp]);
}

impl World for Coast {
    /// Haze over the water in the low sun, and spray where the sea breaks.
    fn mists(&self) -> Vec<Mist> {
        vec![
            Mist {
                colour: vec3(1.1, 0.95, 0.85),
                ..layer(SEA - 1.0, SEA + 8.0, 0.0025, 0.9, 22.0)
            },
            Mist {
                colour: Vec3::splat(1.2),
                ..layer(SEA - 0.5, SEA + 2.0, 0.008, 1.0, 5.0)
            },
        ]
    }

    fn props(&self, props: &mut Props) {
        land(props);
        stacks(props);
        grass(props);
        fence(props);
        quay(props);
        gulls(props);
        village(props);
        lighthouse(props);
    }

    fn mood(&self, here: &Here) -> Mood {
        let mut sum = [Vec3::ZERO; 5];
        let (mut density, mut shine) = (0.0, 0.0);
        for (morning, much) in MORNINGS.iter().zip(here.dawns) {
            let Morning {
                sun,
                way,
                sky,
                ground,
                haze,
                thick,
                shine: shines,
            } = *morning;
            for (sum, part) in sum
                .iter_mut()
                .zip([sun, way.normalize(), sky, ground, haze])
            {
                *sum += part * much;
            }
            density += thick * much;
            shine += shines * much;
        }
        let [sun, way, sky, ground, haze] = sum;
        Mood {
            sun,
            way,
            beams: 0.06,
            sky,
            ground,
            haze: Haze {
                colour: haze,
                density,
                height: 40.0,
            },
            glow: sun.normalize_or_zero() * shine * (1.0 + 0.35 * here.sound.swell),
            spill: 0.0,
        }
    }

    /// The glow of the lighthouse in the haze.
    fn lamps(&self, here: &Here, weight: &dyn Fn(f32) -> f32, lamps: &mut Vec<Lamp>) {
        let [place, _, _] = CAPES[1];
        let z = shore(place) + 14.0;
        for x in here.every(place, PERIOD, 1) {
            let at = vec3(x, height(place, z) + LANTERN, z);
            let lit = GLOW * weight(x);
            lamps.push(Lamp::bulb(at, GLOW_REACH, lit).halo(0.6));
        }
    }
}

/// The sea, in every world: the others stand above it or around it.
pub fn sea() -> [crate::scene::Water; 1] {
    [crate::scene::Water {
        at: vec3(0.0, SEA, -460.0),
        half: Vec2::new(900.0, 448.0),
    }]
}

#[cfg(test)]
#[path = "coast_test.rs"]
mod test;
