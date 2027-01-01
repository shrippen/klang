//! What is built along the way: the track, bridges, tunnels.
//!
//! ```text
//!  profile (z, y) ──swept from node to node──► rails, ballast, deck, tunnel lining
//!      ┌──┐              neighbours share their corners: no gap, no overlap
//!     ─┘  └─
//!  every few metres: sleepers, pillars, lamps
//! ```

use glam::{Affine3A, Mat3, Vec2, Vec3, vec2, vec3};

use super::Surface;
use super::terrain::{ground, noise};
use super::way::{Node, Way};
use crate::light::kelvin;
use crate::mesh::{self, Mesh};
use crate::props::{Layer, Props, Thing};

/// The part these things are of (`Group::part`).
pub const PART: u32 = 21;
/// Nodes that make one mesh.
const CHUNK: usize = 48;
/// Half the gauge.
pub const GAUGE: f32 = 0.72;
const SLEEPERS: u32 = 3;
const STEEL: Vec3 = vec3(0.3, 0.27, 0.25);
const GRAVEL: Vec3 = vec3(0.21, 0.19, 0.17);
const TIMBER: Vec3 = vec3(0.08, 0.052, 0.036);
const STONE: Vec3 = vec3(0.33, 0.31, 0.28);
const IRON: Vec3 = vec3(0.09, 0.1, 0.12);
/// The tunnel's bore: half its width, and the height of the middle of its arch.
pub const BORE: f32 = 4.2;
const SPRING: f32 = 2.6;
const ARCH: usize = 12;
/// Metres from the track where the rock over a tunnel has its corners.
const LID: [f32; 17] = [
    -44.0, -34.0, -26.0, -19.0, -14.0, -10.0, -7.0, -3.5, 0.0, 3.5, 7.0, 10.0, 14.0, 19.0, 26.0,
    34.0, 44.0,
];
/// The stone face of a mouth: half its width, its height, and the ring around the bore.
const HEAD: Vec2 = vec2(6.8, 9.4);
const RING: f32 = 1.0;
/// A pillar every so many nodes, a tunnel's lamp every so many.
const PILLARS: usize = 14;
pub const LAMPS: usize = 5;
/// The lamps' height over the rails: in the window's sight.
pub const LAMP_HIGH: f32 = 3.0;

/// Where a node's track lies: x forward, y up, z right, the origin on the rails' top.
/// A leaning track turns about its inner rail, which stays at the way's height.
pub fn frame(at: Vec3, heading: f32, pitch: f32, bank: f32) -> Affine3A {
    let (sin, cos) = heading.sin_cos();
    let ahead = vec3(cos * pitch.cos(), pitch.sin(), sin * pitch.cos());
    let right = vec3(-sin, 0.0, cos);
    let up = right.cross(ahead);
    let (up, right) = (
        up * bank.cos() + right * bank.sin(),
        right * bank.cos() - up * bank.sin(),
    );
    let raised = at + Vec3::Y * (GAUGE * bank.sin().abs());
    Affine3A::from_mat3_translation(Mat3::from_cols(ahead, up, right), raised)
}

fn frame_of(node: &Node) -> Affine3A {
    frame(node.at, node.heading, node.pitch, node.bank)
}

/// Adds `profile` (points as (z, y)) swept through `frames`; its front is to the left of
/// the profile's way.
fn sweep(mesh: &mut Mesh, frames: &[Affine3A], profile: &[Vec2]) {
    for edge in profile.windows(2) {
        let [a, b] = [edge[0], edge[1]].map(|p| vec3(0.0, p.y, p.x));
        for pair in frames.windows(2) {
            mesh.face([
                pair[0].transform_point3(a),
                pair[1].transform_point3(a),
                pair[1].transform_point3(b),
                pair[0].transform_point3(b),
            ]);
        }
    }
}

fn thing(colour: Vec3, surface: Surface) -> Thing {
    Thing::new(Affine3A::IDENTITY, colour).kind(surface as u32 as f32)
}

fn add(props: &mut Props, layer: Layer, mesh: Mesh, thing: Thing) {
    if !mesh.order.is_empty() {
        props.add(PART, layer, mesh, vec![thing]);
    }
}

/// The runs of nodes where `holds`, cut into pieces of `CHUNK`; neighbours share a node.
fn runs(nodes: &[Node], holds: impl Fn(&Node) -> bool) -> Vec<Vec<Affine3A>> {
    let mut out = Vec::new();
    let mut run: Vec<Affine3A> = Vec::new();
    for node in nodes {
        if holds(node) {
            run.push(frame_of(node));
        }
        if run.len() > CHUNK || (!holds(node) && !run.is_empty()) {
            let last = run[run.len() - 1];
            if run.len() > 1 {
                out.push(std::mem::take(&mut run));
            }
            run.clear();
            if holds(node) {
                run.push(last);
            }
        }
    }
    if run.len() > 1 {
        out.push(run);
    }
    out
}

fn rails(props: &mut Props, nodes: &[Node]) {
    for run in runs(nodes, |n| n.air < 0.5) {
        let mut bed = Mesh::default();
        sweep(
            &mut bed,
            &run,
            &[
                vec2(2.7, -0.5),
                vec2(1.7, -0.17),
                vec2(-1.7, -0.17),
                vec2(-2.7, -0.5),
            ],
        );
        add(
            props,
            Layer::Bare,
            bed,
            thing(GRAVEL, Surface::Gravel).rough(1.0),
        );
        let mut steel = Mesh::default();
        for z in [-GAUGE, GAUGE] {
            sweep(
                &mut steel,
                &run,
                &[
                    vec2(z + 0.04, -0.14),
                    vec2(z + 0.035, 0.0),
                    vec2(z - 0.035, 0.0),
                    vec2(z - 0.04, -0.14),
                ],
            );
        }
        add(
            props,
            Layer::Bare,
            steel,
            thing(STEEL, Surface::Plain).metal(1.0).rough(0.32),
        );
    }
}

fn sleepers(props: &mut Props, nodes: &[Node]) {
    let mut all = Vec::new();
    for pair in nodes.windows(2).filter(|p| p[0].air < 0.5) {
        let (a, b) = (&pair[0], &pair[1]);
        for k in 0..SLEEPERS {
            let u = k as f32 / SLEEPERS as f32;
            let lerp = |x: f32, y: f32| x + (y - x) * u;
            let at = frame(
                a.at.lerp(b.at, u),
                lerp(a.heading, b.heading),
                lerp(a.pitch, b.pitch),
                lerp(a.bank, b.bank),
            );
            let place = Affine3A::from_translation(vec3(0.0, -0.17, 0.0))
                * Affine3A::from_scale(vec3(0.24, 0.12, 2.4));
            all.push(Thing::new(at * place, TIMBER).rough(0.95));
        }
    }
    let group = props.add(PART, Layer::Bare, mesh::block(0.0), all);
    props.sift(group);
}

/// A bridge's deck, its railing and its pillars down to the ground.
fn bridges(props: &mut Props, way: &Way) {
    let nodes = way.nodes();
    for run in runs(nodes, |n| n.deck > 0.05) {
        let mut deck = Mesh::default();
        sweep(&mut deck, &run, &[vec2(-2.3, -1.5), vec2(2.3, -1.5)]);
        sweep(
            &mut deck,
            &run,
            &[
                vec2(2.3, -1.5),
                vec2(2.8, -0.4),
                vec2(2.8, -0.2),
                vec2(-2.8, -0.2),
                vec2(-2.8, -0.4),
                vec2(-2.3, -1.5),
            ],
        );
        add(props, Layer::Solid, deck, thing(STONE, Surface::Stone));
        let mut railing = Mesh::default();
        for z in [-2.65, 2.65] {
            for y in [0.45, 0.95] {
                let (l, h) = (z - 0.05, z + 0.05);
                sweep(
                    &mut railing,
                    &run,
                    &[
                        vec2(h, y - 0.04),
                        vec2(h, y + 0.04),
                        vec2(l, y + 0.04),
                        vec2(l, y - 0.04),
                        vec2(h, y - 0.04),
                    ],
                );
            }
        }
        add(
            props,
            Layer::Bare,
            railing,
            thing(IRON, Surface::Plain).metal(0.8).rough(0.45),
        );
    }
    bridge_props(props, way);
}

/// The posts of a bridge's railing, and its pillars.
fn bridge_props(props: &mut Props, way: &Way) {
    let nodes = way.nodes();
    let mut posts = Vec::new();
    let mut pillars = Vec::new();
    for (i, node) in nodes.iter().enumerate().filter(|(_, n)| n.deck > 0.05) {
        let at = frame_of(node);
        for z in [-2.65, 2.65] {
            let place = Affine3A::from_scale_rotation_translation(
                vec3(0.1, 1.15, 0.1),
                glam::Quat::IDENTITY,
                vec3(0.0, 0.38, z),
            );
            posts.push(Thing::new(at * place, IRON).metal(0.8).rough(0.45));
        }
        if i % PILLARS != 0 || node.deck < 0.9 {
            continue;
        }
        let foot = ground(way, vec2(node.at.x, node.at.z)).y - 3.0;
        let top = node.at.y - 1.4;
        if top - foot < 2.0 {
            continue;
        }
        let level = frame(
            vec3(node.at.x, (top + foot) / 2.0, node.at.z),
            node.heading,
            0.0,
            0.0,
        );
        let size = Affine3A::from_scale(vec3(2.4, top - foot, 4.4));
        pillars.push(Thing::new(level * size, STONE).kind(Surface::Stone as u32 as f32));
    }
    if !posts.is_empty() {
        let group = props.add(PART, Layer::Bare, mesh::block(0.0), posts);
        props.sift(group);
    }
    if !pillars.is_empty() {
        props.add(PART, Layer::Solid, mesh::block(0.03), pillars);
    }
}

/// The bore's outline from the foot of its left wall over to the right one's, as (z, y).
fn arch() -> Vec<Vec2> {
    let mut out = vec![vec2(-BORE, -0.6)];
    out.extend((0..=ARCH).map(|i| {
        let a = std::f32::consts::PI * (1.0 - i as f32 / ARCH as f32);
        vec2(BORE * a.cos(), SPRING + BORE * a.sin())
    }));
    out.push(vec2(BORE, -0.6));
    out
}

/// The outline of the rock over a tunnel at `node`, `depth` metres behind the nearer
/// mouth, left to right, as (z, y): low over the mouth, rising into the mountain, and
/// going into the ground to both sides.
fn lid(way: &Way, node: &Node, depth: f32) -> Vec<Vec2> {
    let right = Vec2::from_angle(node.heading).perp();
    let top = HEAD.y + depth.min(30.0) * 0.7;
    LID.iter()
        .map(|&z| {
            let at = vec2(node.at.x, node.at.z) + right * z;
            let land = ground(way, at).y - node.at.y;
            let rough = 5.0 * noise(at / 13.0) + 1.6 * noise(at / 4.0) - 2.0;
            let shoulder = top - (z.abs() - HEAD.x).max(0.0) * 0.22 + rough;
            let y = if z.abs() > 40.0 {
                land - 1.5
            } else if z.abs() <= HEAD.x {
                top + rough.max(0.0)
            } else {
                shoulder.max(land - 0.6)
            };
            vec2(z, y)
        })
        .collect()
}

/// `count` points evenly along the line through `points`.
fn resampled(points: &[Vec2], count: usize) -> Vec<Vec2> {
    let mut at = vec![0.0];
    for pair in points.windows(2) {
        at.push(at[at.len() - 1] + pair[0].distance(pair[1]));
    }
    let long = at[at.len() - 1];
    (0..count)
        .map(|i| {
            let s = long * i as f32 / (count - 1) as f32;
            let k = at.partition_point(|&a| a < s).clamp(1, points.len() - 1);
            let u = (s - at[k - 1]) / (at[k] - at[k - 1]).max(1e-6);
            points[k - 1].lerp(points[k], u)
        })
        .collect()
}

/// A face of four corners, turned so that its front looks `toward`.
fn facing(mesh: &mut Mesh, mut corners: [Vec3; 4], toward: Vec3) {
    let normal = (corners[2] - corners[0]).cross(corners[3] - corners[1]);
    if normal.dot(toward) < 0.0 {
        corners.reverse();
    }
    mesh.face(corners);
}

/// A point of the mouth's plane: (z, y) there, `out` metres before it.
fn placed(at: &Affine3A, p: Vec2, out: f32) -> Vec3 {
    at.transform_point3(vec3(out, p.y, p.x))
}

/// Faces between two outlines of the same many points, looking `toward`.
fn between(mesh: &mut Mesh, a: &[Vec3], b: &[Vec3], toward: Vec3) {
    for i in 0..a.len() - 1 {
        facing(mesh, [a[i], a[i + 1], b[i + 1], b[i]], toward);
    }
}

/// The masonry of the mouth at `node`: a ring of stones around the bore before a
/// headwall with its coping. `toward`: 1 looks ahead, -1 back.
fn headwall(mesh: &mut Mesh, node: &Node, toward: f32) {
    let at = frame(node.at, node.heading, 0.0, 0.0);
    let out = at.transform_vector3(Vec3::X) * toward;
    let bore = arch();
    let middle = vec2(0.0, SPRING);
    let grown = |by: f32| -> Vec<Vec2> {
        let grow = |p: &Vec2| {
            let off = *p - middle;
            let wider = off + off.normalize_or_zero() * by;
            vec2(wider.x, (middle.y + wider.y).max(-0.6)) - vec2(0.0, 0.0)
        };
        bore.iter().map(grow).collect()
    };
    let ring: Vec<Vec2> = grown(RING);
    let place = |line: &[Vec2], off: f32| -> Vec<Vec3> {
        line.iter().map(|&p| placed(&at, p, off * toward)).collect()
    };
    between(mesh, &place(&bore, 0.7), &place(&ring, 0.7), out);
    between(
        mesh,
        &place(&ring, 0.7),
        &place(&ring, 0.0),
        at.transform_vector3(Vec3::Y),
    );
    between(mesh, &place(&bore, 0.7), &place(&bore, 0.0), -out);
    let frame_line = [
        vec2(-HEAD.x, -0.6),
        vec2(-HEAD.x, HEAD.y),
        vec2(HEAD.x, HEAD.y),
        vec2(HEAD.x, -0.6),
    ];
    let count = 48;
    let inner = resampled(&ring, count);
    let outer = resampled(&frame_line, count);
    between(mesh, &place(&inner, 0.05), &place(&outer, 0.05), out);
    let coping = Affine3A::from_scale_rotation_translation(
        vec3(1.4, 0.6, 2.0 * HEAD.x + 0.8),
        glam::Quat::IDENTITY,
        vec3(0.2 * toward, HEAD.y + 0.2, 0.0),
    );
    mesh.join(&mesh::block(0.08), at * coping, Vec3::ONE);
}

/// The rock around the mouth at `node`: above and beside the headwall out to the lid's
/// outline, column by column, broken up so that it is no slab.
fn cliff(mesh: &mut Mesh, way: &Way, node: &Node, toward: f32) {
    const RINGS: usize = 5;
    let at = frame(node.at, node.heading, 0.0, 0.0);
    let out = at.transform_vector3(Vec3::X) * toward;
    let outline = lid(way, node, 0.0);
    // The height of the outline over `z`, which lies within it.
    let top = |z: f32| {
        let k = outline
            .partition_point(|p| p.x < z)
            .clamp(1, outline.len() - 1);
        let (a, b) = (outline[k - 1], outline[k]);
        a.y + (b.y - a.y) * ((z - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
    };
    let side = HEAD.x - 0.4;
    let beyond = LID.iter().copied().filter(|z| z.abs() > side);
    let (left, right): (Vec<f32>, Vec<f32>) = beyond.partition(|&z| z < 0.0);
    let middle = [-side, -3.5, 0.0, 3.5, side];
    // Beside the headwall the rock reaches down into the ground.
    let across = node.ahead().perp();
    let floor = |z: f32| {
        let at_side = vec2(node.at.x, node.at.z) + across * z;
        (ground(way, at_side).y - node.at.y - 1.5).min(-0.6)
    };
    let parts = [
        ([left, vec![-side]].concat(), None),
        (middle.to_vec(), Some(HEAD.y - 0.4)),
        ([vec![side], right].concat(), None),
    ];
    for (columns, fixed) in parts {
        let rows: Vec<Vec<Vec3>> = (0..=RINGS)
            .map(|k| {
                let share = k as f32 / RINGS as f32;
                columns
                    .iter()
                    .map(|&z| {
                        let foot = fixed.unwrap_or_else(|| floor(z));
                        let p = vec2(z, foot + (top(z).max(foot) - foot) * share);
                        let free = k > 0 && k < RINGS && z.abs() > side + 0.1;
                        let lumps = noise(p / 3.5 + node.at.x) * 2.4 + noise(p / 1.3) * 0.6 - 1.5;
                        placed(&at, p, if free { lumps } else { -0.1 } * toward)
                    })
                    .collect()
            })
            .collect();
        for pair in rows.windows(2) {
            between(mesh, &pair[0], &pair[1], out);
        }
    }
}

fn tunnels(props: &mut Props, way: &Way) {
    let nodes = way.nodes();
    let bore = arch();
    for run in runs(nodes, |n| n.tunnel) {
        let mut lining = Mesh::default();
        sweep(&mut lining, &run, &bore);
        add(
            props,
            Layer::Solid,
            lining,
            thing(STONE * 0.5, Surface::Lining).rough(0.95),
        );
    }
    let (mut rock, mut masonry) = (Mesh::default(), Mesh::default());
    for run in nodes.chunk_by(|a, b| a.tunnel == b.tunnel) {
        if !run[0].tunnel {
            continue;
        }
        let (first, last) = (run[0], run[run.len() - 1]);
        let lids: Vec<Vec<Vec3>> = run
            .iter()
            .map(|n| {
                let at = frame(n.at, n.heading, 0.0, 0.0);
                let depth = (n.s - first.s).min(last.s - n.s);
                let line = lid(way, n, depth);
                line.into_iter().map(|p| placed(&at, p, 0.0)).collect()
            })
            .collect();
        for pair in lids.windows(2) {
            between(&mut rock, &pair[0], &pair[1], Vec3::Y);
        }
        for (node, toward) in [(first, -1.0), (last, 1.0)] {
            cliff(&mut rock, way, &node, toward);
            headwall(&mut masonry, &node, toward);
        }
    }
    add(
        props,
        Layer::Solid,
        masonry,
        thing(STONE * 1.15, Surface::Stone).rough(0.9),
    );
    // One rounded surface, as the ground beside it.
    mesh::weld(&mut rock);
    rock.smooth();
    add(
        props,
        Layer::Solid,
        rock,
        thing(STONE, Surface::Rock).rough(1.0),
    );
    let lamps: Vec<Thing> = nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.tunnel && i % LAMPS == 0)
        .flat_map(|(_, n)| {
            let at = frame_of(n);
            [-1.0, 1.0].map(|side| {
                let place = Affine3A::from_scale_rotation_translation(
                    vec3(0.6, 0.16, 0.12),
                    glam::Quat::IDENTITY,
                    vec3(0.0, LAMP_HIGH, side * (BORE - 0.16)),
                );
                Thing::new(at * place, kelvin(2400.0))
                    .glow(6.0)
                    .kind(Surface::Glow as u32 as f32)
            })
        })
        .collect();
    if !lamps.is_empty() {
        props.add(PART, Layer::Bare, mesh::block(0.02), lamps);
    }
}

/// Kinds of boulders, and places tried for one at each node.
const BOULDERS: usize = 3;
const TRIES: usize = 3;
/// Metres off the track where loose stones lie, and the slopes (rise over run) that have
/// them: what is too steep for grass and not a sheer wall.
const STONY: [f32; 2] = [7.0, 60.0];
const SLOPES: [f32; 2] = [0.45, 1.9];

/// Stones that broke off and lie on the bare slopes by the way.
fn boulders(props: &mut Props, way: &Way) {
    let mut kinds: [Vec<Thing>; BOULDERS] = Default::default();
    let open = |n: &&Node| !n.tunnel && n.deck < 0.05 && n.air < 0.05;
    for (i, node) in way.nodes().iter().enumerate().filter(|(_, n)| open(n)) {
        for k in 0..TRIES {
            let roll =
                |salt: usize| mesh::hash((i * TRIES + k) as f32 * 0.731 + salt as f32 * 17.3);
            let off = STONY[0] + (STONY[1] - STONY[0]) * roll(1) * roll(1);
            let off = if roll(2) < 0.5 { -off } else { off };
            let right = node.ahead().perp();
            let along = node.ahead() * (roll(3) * 2.0);
            let place = vec2(node.at.x, node.at.z) + right * off + along;
            let at = ground(way, place);
            let rise = |step: Vec2| (ground(way, place + step).y - at.y) / step.length();
            let slope = vec2(rise(Vec2::X * 2.0), rise(Vec2::Y * 2.0)).length();
            if !(SLOPES[0]..SLOPES[1]).contains(&slope) || way.clear(place) < STONY[0] - 1.0 {
                continue;
            }
            let size = 0.3 + 1.7 * roll(4).powi(3);
            let turn = glam::Quat::from_euler(
                glam::EulerRot::YXZ,
                roll(5) * 6.3,
                roll(6) - 0.5,
                roll(7) - 0.5,
            );
            let by = Affine3A::from_scale_rotation_translation(
                vec3(size, size * 0.7, size),
                turn,
                at - Vec3::Y * (size * 0.12),
            );
            let tone = STONE * (0.45 + 0.6 * roll(8));
            let stone = Thing::new(by, tone).rough(0.95).seed(roll(9));
            kinds[k % BOULDERS].push(stone.kind(Surface::Boulder as u32 as f32));
        }
    }
    for (kind, things) in kinds.into_iter().enumerate() {
        if !things.is_empty() {
            let group = props.add(
                PART,
                Layer::Bare,
                mesh::boulder(kind as f32 + 1.0, 4),
                things,
            );
            props.sift(group);
        }
    }
}

pub fn props(props: &mut Props, way: &Way) {
    boulders(props, way);
    rails(props, way.nodes());
    sleepers(props, way.nodes());
    bridges(props, way);
    tunnels(props, way);
}
