//! The grain of the alps' surfaces (`Scene::grains`), in the order the shader names them.

use glam::{Vec2, vec2};

use crate::grain::{Grain, piece, rolling, soft};
use crate::light::smoothstep as rise;

/// Layers, as `alps.wgsl` calls them.
pub const NAMES: [&str; 4] = ["FACE", "SCREE", "TURF", "WOOD"];

pub const GRAINS: [Grain; 4] = [
    Grain {
        pattern: face,
        deep: 0.075,
    },
    Grain {
        pattern: scree,
        deep: 0.045,
    },
    Grain {
        pattern: turf,
        deep: 0.03,
    },
    Grain {
        pattern: wood,
        deep: 0.002,
    },
];

/// `at` pushed about by noise, so that no crack is ruled.
fn bent(at: Vec2, cells: i32, much: f32, seed: u32) -> Vec2 {
    let off = |seed| rolling(at, [cells; 2], 4, seed) - 0.5;
    at + vec2(off(seed), off(seed + 9)) * much
}

/// Sharp crests where the noise turns, 0..1.
fn crested(at: Vec2, cells: [i32; 2], octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut share, mut all) = (0.0, 0.5, 0.0);
    for i in 0..octaves {
        let crest = 1.0 - (soft(at, cells.map(|c| c << i), seed + i) * 2.0 - 1.0).abs();
        sum += crest * crest * share;
        all += share;
        share *= 0.55;
    }
    sum / all
}

/// A wall of limestone: pillars that stand before one another, split into blocks by upright
/// joints and, more rarely, along its beds. No joint runs on for ever.
///
/// ```text
///  ▏▒▒▕▓▓▓▏▒▕░░    each pillar at its own depth,
///  ▏▒▒▕▓▓▓▏▒▕░░    its edges broken off,
///  ▁▁▁▁▔▔▔▏▒▁▁▁    a bed's foot across some of them
/// ```
fn face(at: Vec2) -> [f32; 2] {
    let p = bent(bent(at, 3, 0.05, 11), 13, 0.03, 17);
    let pillar = piece(p, [9, 2], 21);
    let block = piece(bent(p, 11, 0.04, 31), [17, 9], 41);
    let chip = piece(bent(at, 19, 0.03, 51), [43, 31], 61);
    let rough = rolling(p, [7, 5], 7, 71);
    let pitted = rolling(at, [44, 30], 5, 81);
    let flutes = crested(p, [12, 2], 5, 111);

    // A slab leans out of the wall its own way.
    let lean = |p: &crate::grain::Piece, much: f32| p.off.x * (p.own[1] - 0.5) * much;
    let mut high = 0.3 * pillar.own[0] + lean(&pillar, 0.4);
    high += 0.2 * block.own[0] + lean(&block, 0.3) + 0.12 * block.off.y * (block.own[0] - 0.4);
    high += 0.07 * chip.own[0] * rise(0.35, 0.6, soft(at, [7, 7], 91));
    high += 0.36 * rough + 0.13 * pitted - 0.2 * flutes;

    // Joints: thin, and only along stretches.
    let joint = (1.0 - rise(0.0, 0.07, pillar.edge)) * rise(0.42, 0.62, soft(at, [7, 9], 97));
    let seam = (1.0 - rise(0.0, 0.07, block.edge)) * rise(0.45, 0.65, soft(at, [9, 7], 101));
    let gash = rise(0.72, 0.95, flutes);
    high -= 0.16 * joint + 0.1 * seam;

    // Beds: bands of their own tone that wander a little.
    let bed = rolling(vec2(0.0, p.y), [1, 11], 3, 131) - 0.5;
    let tone = 0.52
        + 0.14 * (pillar.own[1] - 0.5)
        + 0.2 * (block.own[1] - 0.5)
        + 0.1 * bed
        + 0.55 * (rough - 0.5)
        + 0.34 * (pitted - 0.5)
        - 0.2 * joint
        - 0.12 * seam
        - 0.2 * gash;
    [high, tone]
}

/// Broken stones, large ones among small.
fn scree(at: Vec2) -> [f32; 2] {
    let stone = |cells: i32, seed: u32| {
        let p = piece(
            bent(at, cells, 0.25 / cells as f32, seed + 5),
            [cells; 2],
            seed,
        );
        let lie = 0.35 + 0.65 * p.own[0];
        let tilt = p
            .off
            .dot(Vec2::from_angle(p.own[1] * std::f32::consts::TAU));
        (
            rise(0.0, 0.3, p.edge) * lie * (1.0 + 0.7 * tilt),
            p.own[1],
            p.own[0],
        )
    };
    let (small, tone, _) = stone(58, 201);
    let (mid, mid_tone, _) = stone(26, 211);
    let (large, large_tone, chosen) = stone(11, 221);
    let mut high = 0.3 * small;
    let mut shade = tone;
    if 0.55 * mid > high {
        (high, shade) = (0.55 * mid, mid_tone);
    }
    // Few are large.
    if chosen > 0.72 && large > high {
        (high, shade) = (large, large_tone);
    }
    let grit = rolling(at, [64, 64], 3, 231);
    [
        high + 0.08 * grit,
        0.3 + 0.35 * shade + 0.25 * high + 0.2 * (grit - 0.5),
    ]
}

/// Turf seen from above: tussocks, worn places between them, and the strokes of the blades.
fn turf(at: Vec2) -> [f32; 2] {
    let tussock = piece(bent(at, 12, 0.05, 301), [20, 20], 311);
    let clump = (1.0 - tussock.off.length() * 1.3).max(0.0) * (0.5 + 0.5 * tussock.own[0]);
    let blades = rolling(at, [150, 90], 3, 321);
    let broad = rolling(at, [4, 4], 6, 331);
    let high = 0.5 * clump + 0.3 * blades + 0.35 * broad;
    [
        high,
        0.1 + 0.3 * clump + 0.45 * (blades - 0.5) + 0.75 * broad,
    ]
}

/// Walnut, its grain along u: years as bands that wander and close around a knot's place,
/// dark pores along them.
fn wood(at: Vec2) -> [f32; 2] {
    let wander = rolling(at, [2, 3], 4, 401) - 0.5;
    let figure = rolling(vec2(at.x, at.y + 0.16 * wander), [1, 7], 3, 411);
    // The years: even bands in the figure's height.
    let years = (figure * 46.0).sin() * 0.5 + 0.5;
    let fibres = rolling(at, [7, 190], 3, 421);
    let pores = rise(0.66, 0.8, soft(at, [22, 340], 431)) * (0.4 + 0.6 * years);
    let tone = 0.2 + 0.34 * years + 0.5 * (figure - 0.3) + 0.3 * (fibres - 0.5) - 0.3 * pores;
    [fibres - pores, tone]
}
