//! Clear and faceted: few large planes, each with its own shade; the light does the work.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::kit::{Mat, Model, cutout, gable};
use crate::mesh::{self, hash};
use crate::ride::build::{at, turned};

pub(super) fn models() -> [Model; 5] {
    [house(), tree(), rock(), figure(), lantern()].map(|m| m.faceted(0.2))
}

fn house() -> Model {
    let mut m = Model::default();
    m.block(Mat::Stone, vec3(0.0, 0.18, 0.0), vec3(4.15, 0.36, 3.3), 0.08);
    m.block(Mat::Plaster, vec3(0.0, 1.55, 0.0), vec3(3.9, 2.4, 3.05), 0.04);
    let wall = cutout(&[vec2(-1.95, 2.75), vec2(1.95, 2.75), vec2(0.0, 4.45)], 3.0);
    m.add(Mat::Plaster, &wall, at(Vec3::ZERO, Vec3::ONE));
    gable(&mut m, 4.5, 3.6, [2.65, 4.62], 0.2);
    for x in [-1.15, 1.15] {
        m.block(Mat::Trim, vec3(x, 1.55, 1.54), vec3(0.82, 0.98, 0.09), 0.03);
        m.block(Mat::Glass, vec3(x, 1.55, 1.58), vec3(0.64, 0.8, 0.06), 0.0);
        m.block(Mat::Trim, vec3(x, 1.55, 1.62), vec3(0.05, 0.8, 0.03), 0.0);
        m.block(Mat::Trim, vec3(x, 1.55, 1.62), vec3(0.64, 0.05, 0.03), 0.0);
    }
    m.block(Mat::Timber, vec3(0.0, 1.14, 1.55), vec3(0.82, 1.6, 0.1), 0.03);
    m.block(Mat::Roof, vec3(0.0, 2.1, 1.7), vec3(1.25, 0.12, 0.5), 0.04);
    let diamond = mesh::block(0.0);
    m.add(Mat::Glass, &diamond, turned(vec3(0.0, 3.45, 1.52), vec3(0.4, 0.4, 0.06), vec3(0.0, 0.0, 0.785)));
    m.block(Mat::Stone, vec3(1.15, 4.1, -0.3), vec3(0.5, 1.4, 0.5), 0.06);
    m.block(Mat::Stone, vec3(1.15, 4.86, -0.3), vec3(0.66, 0.14, 0.66), 0.04);
    m
}

fn tree() -> Model {
    let mut m = Model::default();
    m.lathe(Mat::Bark, Vec3::ZERO, &[(0.0, 0.0), (0.5, 0.0), (0.27, 0.4), (0.19, 2.2), (0.11, 3.1), (0.0, 3.2)], 7);
    for (from, to) in [(vec3(0.0, 1.9, 0.0), vec3(-0.9, 2.9, 0.2)), (vec3(0.0, 2.2, 0.0), vec3(0.95, 3.1, -0.1))] {
        m.rod(Mat::Bark, &[from, to], 0.1, 5);
    }
    let clumps = [
        (vec3(0.0, 4.0, 0.0), 2.7, 2.0),
        (vec3(-1.2, 3.1, 0.3), 1.7, 7.0),
        (vec3(1.25, 3.3, -0.1), 1.85, 13.0),
        (vec3(0.35, 5.05, 0.15), 1.55, 23.0),
    ];
    for (place, size, seed) in clumps {
        let crown = mesh::boulder(seed, 6);
        m.add(Mat::Leaf, &crown, turned(place, vec3(size, size * 0.9, size), vec3(seed, seed * 0.5, 0.0)));
    }
    m
}

fn rock() -> Model {
    let mut m = Model::default();
    let stones = [
        (vec3(0.0, 0.55, 0.0), vec3(1.8, 1.45, 1.5), 4.0),
        (vec3(1.0, 0.25, 0.4), vec3(0.8, 0.65, 0.75), 9.0),
        (vec3(-1.05, 0.18, 0.3), vec3(0.6, 0.45, 0.55), 17.0),
    ];
    for (place, size, seed) in stones {
        m.add(Mat::Stone, &mesh::boulder(seed, 6), turned(place, size, vec3(0.1, seed, 0.0)));
    }
    let tuft = mesh::tube(0.0, 4);
    for i in 0..36 {
        let n = i as f32 * 2.1;
        let turn = hash(n) * TAU;
        let out = 0.95 + 0.45 * hash(n + 1.0);
        let high = 0.2 + 0.3 * hash(n + 2.0);
        let place = vec3(turn.cos() * out, high / 2.0, turn.sin() * out * 0.75);
        let by = turned(place, vec3(0.09, high, 0.09), vec3(hash(n + 3.0) - 0.5, turn, hash(n + 4.0) - 0.5));
        m.add(Mat::Leaf, &tuft, by);
    }
    m
}

fn figure() -> Model {
    let mut m = Model::default();
    for x in [-0.11, 0.11] {
        m.block(Mat::Hair, vec3(x, 0.06, 0.05), vec3(0.14, 0.12, 0.3), 0.04);
        m.rod(Mat::Stone, &[vec3(x, 0.1, 0.0), vec3(x * 0.85, 0.75, 0.0)], 0.078, 5);
    }
    let coat = [(0.0, 0.56), (0.27, 0.56), (0.17, 1.02), (0.24, 1.38), (0.09, 1.48), (0.0, 1.48)];
    m.lathe(Mat::Cloth, Vec3::ZERO, &coat, 7);
    for side in [-1.0, 1.0] {
        let line = [vec3(side * 0.21, 1.36, 0.0), vec3(side * 0.31, 1.06, -0.02), vec3(side * 0.29, 0.8, 0.07)];
        m.rod(Mat::Cloth, &line, 0.065, 5);
        m.ball(Mat::Skin, vec3(side * 0.29, 0.73, 0.085), vec3(0.09, 0.12, 0.08), 3);
    }
    m.ball(Mat::Skin, vec3(0.0, 1.67, 0.01), vec3(0.23, 0.28, 0.24), 6);
    m.ball(Mat::Hair, vec3(0.0, 1.76, -0.03), vec3(0.27, 0.19, 0.27), 5);
    m.rod(Mat::Roof, &[vec3(-0.1, 1.49, 0.08), vec3(0.1, 1.49, 0.08), vec3(0.11, 1.2, 0.19)], 0.05, 5);
    m
}

fn lantern() -> Model {
    let mut m = Model::default();
    m.lathe(Mat::Metal, Vec3::ZERO, &[(0.0, 0.0), (0.26, 0.0), (0.12, 0.25), (0.065, 2.35), (0.0, 2.4)], 6);
    m.lathe(Mat::Glass, Vec3::ZERO, &[(0.0, 2.4), (0.15, 2.4), (0.25, 2.88), (0.0, 2.88)], 6);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        let (z, x) = (a.cos(), a.sin());
        m.rod(Mat::Metal, &[vec3(x * 0.155, 2.39, z * 0.155), vec3(x * 0.26, 2.89, z * 0.26)], 0.022, 4);
    }
    m.lathe(Mat::Metal, Vec3::ZERO, &[(0.0, 2.86), (0.36, 2.86), (0.08, 3.14), (0.0, 3.15)], 6);
    m.ball(Mat::Metal, vec3(0.0, 3.2, 0.0), Vec3::splat(0.12), 4);
    m
}
