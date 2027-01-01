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
/// Metres from the track where the rock over a tunnel ends.
const LID: [f32; 7] = [-26.0, -15.0, -8.0, 0.0, 8.0, 15.0, 26.0];
/// A pillar every so many nodes, a tunnel's lamp every so many.
const PILLARS: usize = 14;
const LAMPS: usize = 6;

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

/// The outline of the rock over a tunnel at `node`, left to right, as (z, y).
fn lid(way: &Way, node: &Node) -> Vec<Vec2> {
    let right = Vec2::from_angle(node.heading).perp();
    LID.iter()
        .map(|&z| {
            let at = vec2(node.at.x, node.at.z) + right * z;
            let land = ground(way, at).y - node.at.y;
            let rough = 3.0 * noise(at / 11.0) + 1.2 * noise(at / 3.0);
            let far = z.abs();
            let y = if far > 20.0 {
                land - 1.0
            } else if far > 12.0 {
                land.max(SPRING + BORE + 2.0 + rough)
            } else {
                SPRING + BORE + 2.5 + rough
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

/// The wall of rock around the mouth at `node`, looking `toward`.
fn portal(mesh: &mut Mesh, way: &Way, node: &Node, toward: f32) {
    let at = frame(node.at, node.heading, 0.0, 0.0);
    let place = |p: Vec2| at.transform_point3(vec3(0.0, p.y, p.x));
    let out = at.transform_vector3(Vec3::X) * toward;
    let mut outline = vec![vec2(LID[0], -0.6)];
    outline.extend(lid(way, node));
    outline.push(vec2(LID[LID.len() - 1], -0.6));
    let (inner, outer) = (resampled(&arch(), 40), resampled(&outline, 40));
    for i in 0..39 {
        let corners = [inner[i], inner[i + 1], outer[i + 1], outer[i]].map(place);
        facing(mesh, corners, out);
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
    let mut rock = Mesh::default();
    for i in 0..nodes.len().saturating_sub(1) {
        let (a, b) = (&nodes[i], &nodes[i + 1]);
        if !a.tunnel {
            continue;
        }
        let places = [a, b].map(|n| {
            let at = frame(n.at, n.heading, 0.0, 0.0);
            lid(way, n)
                .into_iter()
                .map(|p| at.transform_point3(vec3(0.0, p.y, p.x)))
                .collect::<Vec<_>>()
        });
        for k in 0..LID.len() - 1 {
            let corners = [
                places[0][k],
                places[1][k],
                places[1][k + 1],
                places[0][k + 1],
            ];
            facing(&mut rock, corners, Vec3::Y);
        }
        if i == 0 || !nodes[i - 1].tunnel {
            portal(&mut rock, way, a, -1.0);
        }
        if !b.tunnel {
            portal(&mut rock, way, b, 1.0);
        }
    }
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
                    vec3(0.5, 0.12, 0.12),
                    glam::Quat::IDENTITY,
                    vec3(0.0, SPRING + 0.9, side * (BORE - 0.12)),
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

pub fn props(props: &mut Props, way: &Way) {
    rails(props, way.nodes());
    sleepers(props, way.nodes());
    bridges(props, way);
    tunnels(props, way);
}
