//! Fine and true to life: real proportions, small bevels, every tile and leaf its own.

use std::f32::consts::{FRAC_PI_2, TAU};

use glam::{Vec3, vec2, vec3};

use super::kit::{Mat, Model, cutout};
use crate::mesh::{self, Mesh, hash};
use crate::ride::build::{at, turned};

pub(super) fn models() -> [Model; 5] {
    [house(), tree(), rock(), figure(), lantern()]
}

fn window(m: &mut Model, x: f32, y: f32) {
    let z = 1.62;
    m.block(Mat::Stone, vec3(x, y - 0.48, z), vec3(0.86, 0.1, 0.2), 0.02);
    m.block(Mat::Glass, vec3(x, y, z - 0.07), vec3(0.62, 0.82, 0.05), 0.005);
    for dx in [-0.35, 0.0, 0.35] {
        let wide = if dx == 0.0 { 0.035 } else { 0.08 };
        m.block(Mat::Timber, vec3(x + dx, y, z), vec3(wide, 0.88, 0.08), 0.01);
    }
    for dy in [-0.42, 0.04, 0.42] {
        m.block(Mat::Timber, vec3(x, y + dy, z), vec3(0.72, 0.05, 0.08), 0.01);
    }
    // Shutters, open against the wall.
    for side in [-1.0, 1.0] {
        for i in 0..7 {
            let slat = vec3(x + side * 0.58, y - 0.36 + i as f32 * 0.12, z - 0.02);
            let slot = mesh::soft_block(vec3(0.34, 0.095, 0.045), 0.01, 1);
            m.tinted(Mat::Leaf, &slot, at(slat, Vec3::ONE), 0.8);
        }
    }
}

fn tiles(m: &mut Model) {
    let (half, eaves, ridge, deep) = (2.35_f32, 2.75, 4.55, 3.8);
    let pitch = ((ridge - eaves) / half).atan();
    let tile = mesh::block(0.04);
    for side in [-1.0, 1.0] {
        for row in 0..11 {
            let up = row as f32 / 11.0;
            for column in 0..15 {
                let n = (row * 31 + column) as f32 + side;
                let shift = if row % 2 == 0 { 0.0 } else { 0.125 };
                let z = -deep / 2.0 + 0.12 + column as f32 * 0.252 + shift;
                let x = side * half * (1.0 - up - 0.04);
                let y = eaves + (ridge - eaves) * (up + 0.04) + 0.045;
                let tip = -side * (pitch + 0.07 + (hash(n) - 0.5) * 0.06);
                let by = turned(vec3(x, y, z), vec3(0.34, 0.05, 0.27), vec3(0.0, (hash(n + 1.0) - 0.5) * 0.04, tip));
                m.tinted(Mat::Roof, &tile, by, 0.75 + 0.5 * hash(n + 2.0));
            }
        }
    }
    m.rod(Mat::Roof, &[vec3(0.0, ridge + 0.05, -1.9), vec3(0.0, ridge + 0.05, 1.9)], 0.11, 10);
}

fn house() -> Model {
    let mut m = Model::default();
    m.block(Mat::Stone, vec3(0.0, 0.2, 0.0), vec3(4.25, 0.4, 3.3), 0.03);
    m.block(Mat::Plaster, vec3(0.0, 1.55, 0.0), vec3(4.0, 2.4, 3.1), 0.02);
    let gable = cutout(&[vec2(-2.0, 2.75), vec2(2.0, 2.75), vec2(0.0, 4.35)], 3.08);
    m.add(Mat::Plaster, &gable, at(Vec3::ZERO, Vec3::ONE));
    tiles(&mut m);
    // Timber framing on the front.
    for x in [-1.98, -0.65, 0.65, 1.98] {
        m.block(Mat::Timber, vec3(x, 1.57, 1.57), vec3(0.13, 2.36, 0.08), 0.015);
    }
    for y in [0.46, 2.72] {
        m.block(Mat::Timber, vec3(0.0, y, 1.58), vec3(4.1, 0.13, 0.09), 0.015);
    }
    window(&mut m, -1.32, 1.55);
    window(&mut m, 1.32, 1.55);
    for i in 0..5 {
        let x = -0.34 + i as f32 * 0.17;
        m.block(Mat::Timber, vec3(x, 1.35, 1.56), vec3(0.155, 1.75, 0.07), 0.02);
    }
    m.ball(Mat::Metal, vec3(0.24, 1.3, 1.63), Vec3::splat(0.09), 8);
    m.block(Mat::Stone, vec3(0.0, 0.2, 1.8), vec3(1.2, 0.2, 0.4), 0.02);
    m.block(Mat::Glass, vec3(0.0, 3.4, 1.55), vec3(0.45, 0.45, 0.04), 0.01);
    m.block(Mat::Timber, vec3(0.0, 3.4, 1.58), vec3(0.04, 0.5, 0.03), 0.005);
    m.block(Mat::Timber, vec3(0.0, 3.4, 1.58), vec3(0.5, 0.04, 0.03), 0.005);
    chimney(&mut m);
    m
}

fn chimney(m: &mut Model) {
    for row in 0..12 {
        for side in 0..2 {
            let x = 1.0 + side as f32 * 0.24 + if row % 2 == 0 { 0.0 } else { 0.03 };
            let centre = vec3(x, 3.45 + row as f32 * 0.11, -0.4);
            let light = 0.7 + 0.6 * hash((row * 2 + side) as f32);
            let brick = mesh::soft_block(vec3(0.23, 0.095, 0.42), 0.012, 1);
            m.tinted(Mat::Roof, &brick, at(centre, Vec3::ONE), light);
        }
    }
    m.block(Mat::Stone, vec3(1.13, 4.82, -0.4), vec3(0.6, 0.1, 0.54), 0.02);
}

/// A limb that forks, down to twigs; the ends are told to `tips`.
fn limb(m: &mut Model, from: Vec3, way: Vec3, [long, wide]: [f32; 2], depth: u32, tips: &mut Vec<Vec3>) {
    let n = from.x * 7.1 + from.y * 13.3 + from.z * 3.7 + depth as f32;
    let bent = way + vec3(hash(n) - 0.5, hash(n + 1.0) - 0.3, hash(n + 2.0) - 0.5) * 0.45;
    let middle = from + way * long * 0.5;
    let end = middle + bent.normalize() * long * 0.55;
    m.rod(Mat::Bark, &[from, middle, end], wide, if depth > 2 { 12 } else { 5 });
    if depth == 0 {
        tips.push(end);
        return;
    }
    let side = way.any_orthonormal_vector();
    for k in 0..3 {
        let turn = glam::Quat::from_axis_angle(way.normalize(), k as f32 * TAU / 3.0 + hash(n) * 6.0);
        let out = (way.normalize() * 0.8 + turn * side * (0.55 + 0.4 * hash(n + k as f32))).normalize();
        limb(m, end, out, [long * 0.72, wide * 0.55], depth - 1, tips);
    }
}

/// A round leaf with a short point, a little cupped, seen from both sides: eight triangles.
fn leaf_card() -> Mesh {
    let mut leaf = Mesh::default();
    let outline = [(0.0, -0.062, 0.0), (0.038, -0.028, 0.012), (0.036, 0.028, 0.012), (0.0, 0.066, 0.0), (-0.036, 0.028, 0.012), (-0.038, -0.028, 0.012)]
        .map(|(x, y, z)| vec3(x, y, z));
    let [foot, low_right, high_right, tip, high_left, low_left] = outline;
    for face in [[foot, low_right, high_right, tip], [foot, tip, high_left, low_left]] {
        leaf.face(face);
        leaf.face([face[0], face[3], face[2], face[1]]);
    }
    leaf
}

fn tree() -> Model {
    let mut m = Model::default();
    let mut tips = Vec::new();
    for k in 0..6 {
        let turn = k as f32 * TAU / 6.0 + 0.3;
        let out = vec3(turn.cos(), 0.0, turn.sin());
        m.rod(Mat::Bark, &[out * 0.75 - Vec3::Y * 0.05, out * 0.28 + Vec3::Y * 0.12, Vec3::Y * 0.6], 0.11, 8);
    }
    limb(&mut m, Vec3::ZERO, Vec3::Y, [2.1, 0.27], 4, &mut tips);
    let leaf = leaf_card();
    for (t, tip) in tips.iter().enumerate() {
        for i in 0..115 {
            let n = (t * 131 + i) as f32;
            let spread = vec3(hash(n) - 0.5, hash(n + 1.0) - 0.5, hash(n + 2.0) - 0.5) * 1.05;
            let tilt = vec3(hash(n + 3.0) - 0.5, hash(n + 4.0), hash(n + 5.0) - 0.5) * 2.6;
            let by = turned(*tip + spread, Vec3::splat(0.8 + 0.7 * hash(n + 6.0)), tilt);
            m.tinted(Mat::Leaf, &leaf, by, 0.75 + 0.55 * hash(n + 7.0));
        }
    }
    // The crown is lit as one round thing, not leaf by leaf.
    m.domed(Mat::Leaf, &tips, 0.6);
    m
}

fn rock() -> Model {
    let mut m = Model::default();
    let big = mesh::boulder(3.0, 30);
    m.add(Mat::Stone, &big, turned(vec3(0.0, 0.5, 0.0), vec3(1.9, 1.35, 1.5), vec3(0.1, 0.4, 0.05)));
    let small = mesh::boulder(11.0, 6);
    for i in 0..26 {
        let n = i as f32 * 3.3;
        let turn = hash(n) * TAU;
        let out = 0.9 + 0.7 * hash(n + 1.0);
        let size = 0.08 + 0.34 * hash(n + 2.0).powi(3);
        let place = vec3(turn.cos() * out, size * 0.25, turn.sin() * out * 0.7);
        m.add(Mat::Stone, &small, turned(place, Vec3::splat(size), vec3(n, n * 0.7, 0.0)));
    }
    let blade = cutout(&[vec2(-0.012, 0.0), vec2(0.012, 0.0), vec2(0.03, 0.34)], 0.003);
    for i in 0..220 {
        let n = i as f32 * 1.9;
        let turn = hash(n) * TAU;
        let out = 0.95 + 0.35 * hash(n + 1.0);
        let place = vec3(turn.cos() * out, 0.0, turn.sin() * out * 0.75);
        let by = turned(place, Vec3::splat(0.5 + 0.8 * hash(n + 2.0)), vec3(hash(n + 3.0) - 0.5, turn, hash(n + 4.0) - 0.5));
        m.add(Mat::Leaf, &blade, by);
    }
    m
}

fn figure() -> Model {
    let mut m = Model::default();
    for x in [-0.11, 0.11] {
        m.block(Mat::Hair, vec3(x, 0.05, 0.05), vec3(0.11, 0.1, 0.28), 0.04);
        m.rod(Mat::Stone, &[vec3(x, 0.08, 0.0), vec3(x * 0.95, 0.5, 0.015), vec3(x * 0.8, 0.93, 0.0)], 0.07, 14);
    }
    let coat = [(0.0, 0.55), (0.235, 0.55), (0.22, 0.75), (0.165, 1.02), (0.2, 1.28), (0.2, 1.4), (0.13, 1.47), (0.06, 1.5), (0.0, 1.5)];
    m.lathe(Mat::Cloth, Vec3::ZERO, &coat, 40);
    for side in [-1.0, 1.0] {
        let line = [vec3(side * 0.2, 1.39, 0.0), vec3(side * 0.28, 1.1, -0.02), vec3(side * 0.265, 0.82, 0.07)];
        m.rod(Mat::Cloth, &line, 0.058, 16);
        m.ball(Mat::Skin, vec3(side * 0.262, 0.76, 0.085), vec3(0.07, 0.11, 0.055), 12);
    }
    for i in 0..4 {
        m.ball(Mat::Metal, vec3(0.03, 0.82 + i as f32 * 0.14, 0.2), Vec3::splat(0.028), 6);
    }
    face(&mut m);
    m
}

fn face(m: &mut Model) {
    m.rod(Mat::Skin, &[vec3(0.0, 1.45, 0.0), vec3(0.0, 1.57, 0.01)], 0.05, 14);
    m.ball(Mat::Skin, vec3(0.0, 1.66, 0.015), vec3(0.17, 0.22, 0.19), 24);
    m.ball(Mat::Skin, vec3(0.0, 1.645, 0.11), vec3(0.03, 0.055, 0.04), 8);
    for x in [-0.035, 0.035] {
        m.ball(Mat::Hair, vec3(x, 1.68, 0.103), Vec3::splat(0.018), 5);
        m.ball(Mat::Skin, vec3(x * 2.55, 1.655, 0.01), vec3(0.025, 0.05, 0.035), 6);
    }
    // Scarf and hat.
    let ring: Vec<Vec3> = (0..=20)
        .map(|i| {
            let a = i as f32 / 20.0 * TAU;
            vec3(a.cos() * 0.085, 1.5, a.sin() * 0.08)
        })
        .collect();
    m.rod(Mat::Roof, &ring, 0.035, 10);
    m.rod(Mat::Roof, &[vec3(0.05, 1.49, 0.09), vec3(0.08, 1.2, 0.2)], 0.035, 8);
    let hat = [(0.0, 1.735), (0.16, 1.735), (0.16, 1.748), (0.1, 1.755), (0.092, 1.85), (0.06, 1.875), (0.0, 1.875)];
    m.lathe(Mat::Timber, vec3(0.0, 0.0, 0.0), &hat, 32);
}

fn lantern() -> Model {
    let mut m = Model::default();
    let post = [(0.0, 0.0), (0.24, 0.0), (0.24, 0.08), (0.17, 0.12), (0.15, 0.3), (0.09, 0.38), (0.065, 0.55), (0.05, 2.25), (0.08, 2.3), (0.05, 2.36), (0.04, 2.45), (0.0, 2.45)];
    m.lathe(Mat::Metal, Vec3::ZERO, &post, 24);
    m.rod(Mat::Metal, &[vec3(-0.3, 2.22, 0.0), vec3(0.3, 2.22, 0.0)], 0.02, 8);
    for side in [-1.0, 1.0] {
        let curl: Vec<Vec3> = (0..=14)
            .map(|i| {
                let a = i as f32 / 14.0 * TAU * 0.8;
                let r = 0.1 - i as f32 * 0.005;
                vec3(side * (0.2 - r * a.sin()), 2.12 - r * a.cos() + 0.02, 0.0)
            })
            .collect();
        m.rod(Mat::Metal, &curl, 0.012, 6);
    }
    let cage = [(0.0, 2.48), (0.14, 2.48), (0.2, 2.86), (0.0, 2.86)];
    m.lathe(Mat::Glass, Vec3::ZERO, &cage, 6);
    for i in 0..6 {
        let a = FRAC_PI_2 + i as f32 / 6.0 * TAU;
        let (x, z) = (a.cos(), a.sin());
        m.rod(Mat::Metal, &[vec3(x * 0.145, 2.47, z * 0.145), vec3(x * 0.208, 2.87, z * 0.208)], 0.012, 6);
    }
    let cap = [(0.0, 2.85), (0.27, 2.86), (0.25, 2.9), (0.1, 3.02), (0.06, 3.04), (0.05, 3.1), (0.015, 3.12), (0.035, 3.17), (0.0, 3.22)];
    m.lathe(Mat::Metal, Vec3::ZERO, &cap, 24);
    m.lathe(Mat::Metal, Vec3::ZERO, &[(0.0, 2.43), (0.17, 2.45), (0.17, 2.49), (0.0, 2.5)], 24);
    m
}
