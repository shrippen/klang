//! A painted model of a model railway: chunky, soft edges, big roofs, round crowns,
//! figures like wooden pegs.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::kit::{Mat, Model, cutout};
use crate::mesh::{self, hash};
use crate::ride::build::{at, turned};

pub(super) fn models() -> [Model; 5] {
    [house(), tree(), rock(), figure(), lantern()]
}

fn house() -> Model {
    let mut m = Model::default();
    m.block(Mat::Stone, vec3(0.0, 0.18, 0.0), vec3(3.9, 0.36, 3.2), 0.12);
    m.block(Mat::Plaster, vec3(0.0, 1.45, 0.0), vec3(3.6, 2.3, 2.9), 0.2);
    let gable = cutout(&[vec2(-1.75, 2.5), vec2(1.75, 2.5), vec2(0.0, 4.55)], 2.8);
    m.add(Mat::Plaster, &gable, at(Vec3::ZERO, Vec3::ONE));
    // A roof too big for it, in fat rows of shingles.
    let row = mesh::soft_block(vec3(0.6, 0.2, 3.5), 0.09, 2);
    for side in [-1.0, 1.0] {
        for i in 0..6 {
            let up = i as f32 / 5.0;
            let place = vec3(side * (2.3 - 2.18 * up), 2.45 + 2.32 * up, 0.0);
            let by = turned(place, Vec3::ONE, vec3(0.0, 0.0, -side * 0.9));
            m.tinted(Mat::Roof, &row, by, 0.85 + 0.3 * hash(i as f32 + side));
        }
    }
    m.rod(Mat::Timber, &[vec3(0.0, 4.9, -1.85), vec3(0.0, 4.9, 1.85)], 0.16, 12);
    for x in [-1.05, 1.05] {
        m.block(Mat::Trim, vec3(x, 1.5, 1.45), vec3(0.95, 1.0, 0.16), 0.07);
        m.block(Mat::Glass, vec3(x, 1.5, 1.52), vec3(0.66, 0.72, 0.08), 0.03);
        m.block(Mat::Trim, vec3(x, 1.5, 1.57), vec3(0.08, 0.72, 0.05), 0.02);
        m.block(Mat::Trim, vec3(x, 1.5, 1.57), vec3(0.66, 0.08, 0.05), 0.02);
        m.block(Mat::Timber, vec3(x, 0.88, 1.56), vec3(1.0, 0.24, 0.3), 0.07);
        for k in 0..5 {
            let place = vec3(x - 0.34 + k as f32 * 0.17, 1.04, 1.62);
            m.ball(if k % 2 == 0 { Mat::Roof } else { Mat::Leaf }, place, Vec3::splat(0.2), 6);
        }
    }
    m.block(Mat::Timber, vec3(0.0, 0.98, 1.45), vec3(0.78, 1.55, 0.16), 0.08);
    m.ball(Mat::Glass, vec3(0.22, 0.95, 1.55), Vec3::splat(0.11), 8);
    let round = mesh::tube(1.0, 20);
    m.add(Mat::Trim, &round, turned(vec3(0.0, 3.35, 1.42), vec3(0.66, 0.14, 0.66), vec3(1.5708, 0.0, 0.0)));
    m.add(Mat::Glass, &round, turned(vec3(0.0, 3.35, 1.46), vec3(0.42, 0.14, 0.42), vec3(1.5708, 0.0, 0.0)));
    m.block(Mat::Stone, vec3(1.15, 4.2, -0.3), vec3(0.62, 1.3, 0.62), 0.14);
    m.block(Mat::Trim, vec3(1.15, 4.92, -0.3), vec3(0.8, 0.2, 0.8), 0.08);
    m
}

fn tree() -> Model {
    let mut m = Model::default();
    let trunk = [vec3(0.0, -0.1, 0.0), vec3(0.14, 0.9, 0.0), vec3(-0.08, 1.8, 0.05), vec3(0.05, 2.9, 0.0)];
    m.rod(Mat::Bark, &mesh::curve(&trunk, 5), 0.34, 14);
    for k in 0..4 {
        let turn = k as f32 * TAU / 4.0 + 0.5;
        m.ball(Mat::Bark, vec3(turn.cos() * 0.34, 0.08, turn.sin() * 0.34), vec3(0.5, 0.3, 0.5), 8);
    }
    let crown = mesh::boulder(5.0, 14);
    let clumps = [
        (vec3(0.0, 3.9, 0.0), 2.6),
        (vec3(-1.15, 3.1, 0.25), 1.75),
        (vec3(1.2, 3.25, -0.1), 1.9),
        (vec3(0.45, 4.85, 0.2), 1.6),
        (vec3(-0.7, 4.55, -0.25), 1.5),
    ];
    for (i, (place, size)) in clumps.into_iter().enumerate() {
        let n = i as f32;
        let by = turned(place, vec3(size, size * 0.85, size), vec3(n, n * 2.0, 0.0));
        m.tinted(Mat::Leaf, &crown, by, 0.8 + 0.4 * hash(n));
        // Flecks of foam flock.
        for k in 0..70 {
            let s = (i * 70 + k) as f32;
            let turn = hash(s) * TAU;
            let up = hash(s + 1.0) * 2.0 - 1.0;
            let out = (1.0 - up * up).sqrt();
            let spot = place + vec3(turn.cos() * out, up * 0.85, turn.sin() * out) * size * 0.5;
            let fleck = Vec3::splat(0.1 + 0.11 * hash(s + 2.0));
            m.tinted(Mat::Leaf, &mesh::ball(4), at(spot, fleck), 0.8 + 0.7 * hash(s + 3.0));
        }
    }
    m
}

fn rock() -> Model {
    let mut m = Model::default();
    let soft = mesh::soft_block(Vec3::ONE, 0.3, 3);
    let stones = [
        (vec3(-0.1, 0.55, 0.0), vec3(1.5, 1.2, 1.2), 0.35),
        (vec3(0.75, 0.3, 0.45), vec3(0.85, 0.7, 0.8), -0.5),
        (vec3(-0.95, 0.2, 0.4), vec3(0.65, 0.5, 0.6), 0.9),
    ];
    for (place, size, turn) in stones {
        m.add(Mat::Stone, &soft, turned(place, size, vec3(0.05, turn, -0.07)));
        let moss = place + Vec3::Y * size.y * 0.45;
        m.ball(Mat::Leaf, moss, vec3(size.x * 0.75, size.y * 0.22, size.z * 0.75), 10);
    }
    for i in 0..14 {
        let n = i as f32 * 2.7;
        let turn = hash(n) * TAU;
        let place = vec3(turn.cos() * 1.35, 0.09, turn.sin() * 0.9);
        m.tinted(Mat::Leaf, &mesh::ball(5), at(place, vec3(0.3, 0.24, 0.3)), 0.8 + 0.5 * hash(n + 1.0));
    }
    m
}

fn figure() -> Model {
    let mut m = Model::default();
    for x in [-0.12, 0.12] {
        m.block(Mat::Hair, vec3(x, 0.08, 0.05), vec3(0.19, 0.17, 0.34), 0.07);
        m.rod(Mat::Stone, &[vec3(x, 0.1, 0.0), vec3(x, 0.6, 0.0)], 0.095, 12);
    }
    let coat = [(0.0, 0.5), (0.31, 0.5), (0.33, 0.57), (0.21, 1.05), (0.23, 1.2), (0.15, 1.33), (0.0, 1.36)];
    m.lathe(Mat::Cloth, Vec3::ZERO, &coat, 24);
    for side in [-1.0, 1.0] {
        m.rod(Mat::Cloth, &[vec3(side * 0.21, 1.2, 0.0), vec3(side * 0.33, 0.82, 0.05)], 0.085, 12);
        m.ball(Mat::Skin, vec3(side * 0.34, 0.76, 0.06), Vec3::splat(0.13), 8);
    }
    m.ball(Mat::Skin, vec3(0.0, 1.6, 0.0), vec3(0.44, 0.46, 0.42), 20);
    for x in [-0.085, 0.085] {
        m.ball(Mat::Hair, vec3(x, 1.62, 0.2), Vec3::splat(0.05), 6);
        m.ball(Mat::Roof, vec3(x * 1.75, 1.54, 0.17), vec3(0.085, 0.06, 0.04), 6);
    }
    m.ball(Mat::Hair, vec3(0.0, 1.71, -0.04), vec3(0.47, 0.36, 0.44), 14);
    let hat = [(0.0, 1.78), (0.3, 1.77), (0.31, 1.81), (0.17, 1.83), (0.15, 2.0), (0.0, 2.02)];
    m.lathe(Mat::Roof, Vec3::ZERO, &hat, 20);
    m.block(Mat::Timber, vec3(0.43, 0.56, 0.06), vec3(0.14, 0.3, 0.36), 0.05);
    m
}

fn lantern() -> Model {
    let mut m = Model::default();
    let post = [(0.0, 0.0), (0.32, 0.0), (0.3, 0.14), (0.17, 0.2), (0.11, 0.45), (0.095, 2.2), (0.16, 2.28), (0.0, 2.34)];
    m.lathe(Mat::Metal, Vec3::ZERO, &post, 16);
    m.block(Mat::Glass, vec3(0.0, 2.65, 0.0), vec3(0.46, 0.55, 0.46), 0.16);
    for x in [-0.23, 0.23] {
        for z in [-0.23, 0.23] {
            m.rod(Mat::Metal, &[vec3(x * 0.85, 2.36, z * 0.85), vec3(x, 2.93, z)], 0.04, 8);
        }
    }
    let cap = [(0.0, 2.9), (0.46, 2.9), (0.44, 2.99), (0.14, 3.2), (0.0, 3.22)];
    m.lathe(Mat::Roof, Vec3::ZERO, &cap, 16);
    m.ball(Mat::Metal, vec3(0.0, 3.3, 0.0), Vec3::splat(0.17), 10);
    m
}
