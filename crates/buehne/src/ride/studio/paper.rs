//! A paper theatre: every thing a few layers of cut card, one behind the other, their cut
//! edges light.

use glam::{Vec2, Vec3, vec2, vec3};

use super::kit::{Mat, Model, blob, cutout};
use crate::ride::build::at;

const CARD: f32 = 0.09;

pub(super) fn models() -> [Model; 5] {
    [house(), tree(), rock(), figure(), lantern()]
}

/// A sheet of `outline` at depth `z`.
fn sheet(m: &mut Model, mat: Mat, outline: &[Vec2], z: f32, light: f32) {
    m.tinted(mat, &cutout(outline, CARD), at(vec3(0.0, 0.0, z), Vec3::ONE), light);
}

fn rect([x, y]: [f32; 2], [wide, high]: [f32; 2]) -> [Vec2; 4] {
    let (l, r) = (x - wide / 2.0, x + wide / 2.0);
    let (b, t) = (y - high / 2.0, y + high / 2.0);
    [vec2(l, b), vec2(r, b), vec2(r, t), vec2(l, t)]
}

fn house() -> Model {
    let mut m = Model::default();
    sheet(&mut m, Mat::Stone, &rect([1.15, 4.1], [0.5, 1.5]), -0.35, 1.0);
    let roof = [vec2(-2.55, 2.55), vec2(2.55, 2.55), vec2(1.9, 3.2), vec2(0.0, 4.95), vec2(-1.9, 3.2)];
    sheet(&mut m, Mat::Roof, &roof, -0.2, 1.0);
    // Scalloped rows of tiles.
    for row in 0..4 {
        let y = 2.62 + row as f32 * 0.46;
        let half = 2.35 - row as f32 * 0.55;
        let mut edge = vec![vec2(half - 0.2, y + 0.36), vec2(-half + 0.2, y + 0.36)];
        let count = (half * 2.0 / 0.4) as i32;
        for i in 0..=count * 2 {
            let x = -half + i as f32 * half / count as f32;
            edge.push(vec2(x, if i % 2 == 0 { y + 0.14 } else { y }));
        }
        sheet(&mut m, Mat::Roof, &edge, -0.1 + row as f32 * 0.02, 1.15 + 0.1 * (row % 2) as f32);
    }
    sheet(&mut m, Mat::Plaster, &[vec2(-1.95, 0.0), vec2(1.95, 0.0), vec2(1.95, 2.62), vec2(-1.95, 2.62)], 0.05, 1.0);
    for x in [-1.15, 1.15] {
        sheet(&mut m, Mat::Trim, &rect([x, 1.45], [0.9, 1.05]), 0.15, 1.0);
        for dx in [-0.19, 0.19] {
            for dy in [-0.22, 0.22] {
                sheet(&mut m, Mat::Glass, &rect([x + dx, 1.45 + dy], [0.31, 0.37]), 0.2, 1.0);
            }
        }
        sheet(&mut m, Mat::Leaf, &blob(vec2(x, 0.82), vec2(0.55, 0.19), 14, 0.5, x), 0.27, 1.0);
    }
    let door = [vec2(-0.42, 0.0), vec2(0.42, 0.0), vec2(0.42, 1.55), vec2(0.2, 1.86), vec2(-0.2, 1.86), vec2(-0.42, 1.55)];
    sheet(&mut m, Mat::Timber, &door, 0.17, 1.0);
    sheet(&mut m, Mat::Glass, &blob(vec2(0.0, 3.45), vec2(0.27, 0.27), 16, 0.0, 0.0), 0.12, 1.0);
    m
}

fn tree() -> Model {
    let mut m = Model::default();
    let trunk = [
        vec2(-0.55, 0.0), vec2(0.5, 0.0), vec2(0.2, 0.45), vec2(0.16, 2.0), vec2(0.95, 3.1),
        vec2(0.75, 3.2), vec2(0.05, 2.5), vec2(0.04, 3.6), vec2(-0.14, 3.6), vec2(-0.17, 2.3),
        vec2(-1.0, 3.0), vec2(-1.1, 2.82), vec2(-0.22, 1.75), vec2(-0.24, 0.45),
    ];
    sheet(&mut m, Mat::Bark, &trunk, 0.0, 1.0);
    let layers = [
        (vec2(0.0, 4.2), vec2(1.75, 1.45), -0.28, 0.6),
        (vec2(-1.05, 3.35), vec2(1.0, 0.8), -0.14, 0.8),
        (vec2(1.1, 3.55), vec2(1.05, 0.85), 0.14, 1.0),
        (vec2(-0.15, 4.45), vec2(1.2, 0.95), 0.26, 1.25),
        (vec2(0.45, 3.95), vec2(0.65, 0.55), 0.38, 1.55),
    ];
    for (i, (centre, radii, z, light)) in layers.into_iter().enumerate() {
        sheet(&mut m, Mat::Leaf, &blob(centre, radii, 34, 0.24, i as f32 * 11.0), z, light);
    }
    m
}

fn rock() -> Model {
    let mut m = Model::default();
    let back = [vec2(-1.05, 0.0), vec2(1.1, 0.0), vec2(0.85, 0.9), vec2(0.2, 1.45), vec2(-0.5, 1.1)];
    sheet(&mut m, Mat::Stone, &back, -0.2, 0.7);
    let middle = [vec2(-1.3, 0.0), vec2(0.6, 0.0), vec2(0.35, 0.65), vec2(-0.45, 0.95), vec2(-1.0, 0.55)];
    sheet(&mut m, Mat::Stone, &middle, 0.02, 1.0);
    let front = [vec2(0.0, 0.0), vec2(1.4, 0.0), vec2(1.15, 0.5), vec2(0.6, 0.68), vec2(0.2, 0.4)];
    sheet(&mut m, Mat::Stone, &front, 0.2, 1.35);
    for (x, z) in [(-1.25, 0.3), (-0.15, 0.36), (1.35, 0.32), (0.75, -0.32)] {
        let grass = [
            vec2(x - 0.3, 0.0), vec2(x + 0.3, 0.0), vec2(x + 0.34, 0.34), vec2(x + 0.14, 0.14),
            vec2(x + 0.08, 0.5), vec2(x - 0.05, 0.16), vec2(x - 0.25, 0.4), vec2(x - 0.16, 0.12),
        ];
        sheet(&mut m, Mat::Leaf, &grass, z, 1.2);
    }
    m
}

fn figure() -> Model {
    let mut m = Model::default();
    for x in [-0.11, 0.11] {
        sheet(&mut m, Mat::Stone, &rect([x, 0.34], [0.12, 0.68]), -0.06, 1.0);
        sheet(&mut m, Mat::Hair, &blob(vec2(x * 1.2, 0.05), vec2(0.11, 0.06), 10, 0.0, 0.0), 0.0, 1.0);
    }
    let coat = [vec2(-0.3, 0.55), vec2(0.3, 0.55), vec2(0.18, 1.05), vec2(0.24, 1.4), vec2(0.08, 1.5), vec2(-0.08, 1.5), vec2(-0.24, 1.4), vec2(-0.18, 1.05)];
    sheet(&mut m, Mat::Cloth, &coat, 0.02, 1.0);
    for side in [-1.0, 1.0] {
        let arm = [vec2(side * 0.16, 1.4), vec2(side * 0.27, 1.34), vec2(side * 0.37, 0.8), vec2(side * 0.28, 0.77)];
        let arm = if side > 0.0 { [arm[3], arm[2], arm[1], arm[0]] } else { arm };
        sheet(&mut m, Mat::Cloth, &arm, 0.11, 1.45);
        sheet(&mut m, Mat::Skin, &blob(vec2(side * 0.33, 0.73), vec2(0.05, 0.065), 10, 0.0, 0.0), 0.14, 1.0);
    }
    sheet(&mut m, Mat::Skin, &blob(vec2(0.0, 1.67), vec2(0.13, 0.16), 20, 0.0, 0.0), 0.1, 1.0);
    let hat = [vec2(-0.22, 1.76), vec2(0.22, 1.76), vec2(0.12, 1.81), vec2(0.11, 1.98), vec2(-0.11, 1.98), vec2(-0.12, 1.81)];
    sheet(&mut m, Mat::Timber, &hat, 0.19, 1.0);
    sheet(&mut m, Mat::Roof, &[vec2(-0.13, 1.46), vec2(0.13, 1.46), vec2(0.13, 1.54), vec2(-0.13, 1.54)], 0.17, 1.0);
    sheet(&mut m, Mat::Roof, &[vec2(0.03, 1.12), vec2(0.13, 1.15), vec2(0.1, 1.47), vec2(0.02, 1.47)], 0.2, 1.3);
    for i in 0..3 {
        sheet(&mut m, Mat::Trim, &blob(vec2(-0.02, 0.85 + i as f32 * 0.17), vec2(0.025, 0.025), 8, 0.0, 0.0), 0.12, 1.0);
    }
    m
}

fn lantern() -> Model {
    let mut m = Model::default();
    let post = [
        vec2(-0.28, 0.0), vec2(0.28, 0.0), vec2(0.1, 0.22), vec2(0.06, 0.5), vec2(0.055, 2.25),
        vec2(0.24, 2.4), vec2(-0.24, 2.4), vec2(-0.055, 2.25), vec2(-0.06, 0.5), vec2(-0.1, 0.22),
    ];
    sheet(&mut m, Mat::Metal, &post, 0.0, 1.0);
    sheet(&mut m, Mat::Glass, &[vec2(-0.18, 2.4), vec2(0.18, 2.4), vec2(0.26, 2.9), vec2(-0.26, 2.9)], -0.02, 1.0);
    for x in [-0.22, 0.0, 0.22] {
        sheet(&mut m, Mat::Metal, &rect([x, 2.65], [0.035, 0.52]), 0.07, 1.4);
    }
    let cap = [vec2(-0.42, 2.9), vec2(0.42, 2.9), vec2(0.2, 3.02), vec2(0.06, 3.22), vec2(-0.06, 3.22), vec2(-0.2, 3.02)];
    sheet(&mut m, Mat::Metal, &cap, 0.1, 1.0);
    m
}
