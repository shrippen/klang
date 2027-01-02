//! The mountains around the way: a height for every place, and what grows there.
//!
//! ```text
//!        wall                                    peaks far off
//!   ╲    (left)                 rise (right)    ╱‾╲  ╱╲
//!    ╲______   bed ▁▁▂▂ ▼ ▁▁  ______╱‾‾‾      ╱    ╲╱  ╲
//!      deep ╲______   ╱ rail ╲__╱
//!                  ╲_╱      within `BED` the ground is the bed, never higher
//! ```

use std::sync::Arc;

use glam::{Vec2, Vec3, vec2, vec3};

use super::way::{Near, Way};
use crate::land::{Form, Land, Plant, Spot};
use crate::light::smoothstep as rise;

/// Metres from the rail's top down to the bed.
pub const BED: f32 = 0.35;
/// Metres to each side of the track where the ground is the bed, and over which it goes
/// over into the land.
const FLAT: f32 = 5.0;
const SHOULDER: f32 = 7.0;
/// How deep the valley under a bridge is, and the gap under a leap.
const GORGE: f32 = 45.0;
const GAP: f32 = 110.0;
/// Metres seen, and between two samples near the eye.
pub const SIGHT: f32 = 8000.0;
const CELL: f32 = 1.0;

fn hash(x: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

pub fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, z) = (cell.x as i32, cell.y as i32);
    let near = hash(x, z) + (hash(x + 1, z) - hash(x, z)) * f.x;
    let far = hash(x, z + 1) + (hash(x + 1, z + 1) - hash(x, z + 1)) * f.x;
    near + (far - near) * f.y
}

fn turned(p: Vec2) -> Vec2 {
    vec2(p.x * 1.7 - p.y * 1.1, p.x * 1.1 + p.y * 1.7) + 9.1
}

fn rolling(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p) = (0.0, 0.5, at);
    for _ in 0..octaves {
        sum += noise(p) * share;
        p = turned(p);
        share *= 0.5;
    }
    sum
}

/// Sharp crests, 0..1.
fn ridged(at: Vec2, octaves: i32) -> f32 {
    let (mut sum, mut share, mut p, mut carry) = (0.0, 0.5, at, 1.0);
    for _ in 0..octaves {
        let crest = 1.0 - (noise(p) * 2.0 - 1.0).abs();
        let crest = crest * crest * carry;
        sum += crest * share;
        carry = (crest * 1.6).min(1.0);
        p = turned(p);
        share *= 0.5;
    }
    sum
}

/// The land between the walls and the peaks, as the nodes around shape it.
fn shaped(n: &Near, at: Vec2) -> f32 {
    let [deep, away, wall, right, _] = n.around.form;
    // Metres off the track, its line a little ragged farther off.
    let d = n.far + (rolling(at / 23.0, 3) - 0.45) * 9.0 * rise(9.0, 30.0, n.far);
    let foot = (away * 0.55).min(24.0 + deep * 1.05).max(7.0);
    // A ridge keeps a shoulder before the window: one sees it end.
    let bank = 5.0 + 15.0 * rise(-10.0, -100.0, -right);
    let fall = 1.0 - (1.0 - ((d - bank) / (foot - 5.0).max(1.0)).clamp(0.0, 1.0)).powi(2);
    let left = -deep * fall
        + (wall + deep) * rise(away, away + 8.0 + wall.max(0.0) * 0.55 + away * 0.25, d);
    let up = right * rise(FLAT, 11.0 + right.abs() * 0.75, d);
    let share = rise(-0.45, 0.45, n.side);
    let from = 150.0 + (away + 40.0 - 150.0).max(0.0) * share;
    // Ridges that wind and branch.
    let crooked = at + (vec2(rolling(at / 310.0, 3), rolling(at / 310.0 + 40.0, 3)) - 0.45) * 190.0;
    let peaks = rise(from, from + 900.0, n.far) * (70.0 + 690.0 * ridged(crooked / 620.0 + 3.0, 8));
    // Crags in every wall, none near the bed.
    let steep = (wall.max(right).max(deep) / 60.0).clamp(0.3, 1.6);
    let open = away > 700.0;
    let (from, to) = if open { (26.0, 90.0) } else { (9.0, 34.0) };
    // Far off the samples lie wider apart than these are broad.
    let close = 1.0 - 0.8 * rise(400.0, 1500.0, n.far);
    let lumps = (ridged(at / 34.0, 5) - 0.42) * 15.0 * steep * rise(from, to, n.far) * close
        + (rolling(at / 8.0, 3) - 0.45) * 1.6 * rise(FLAT, FLAT + 6.0, n.far);
    let whole = up + (left - up) * share + peaks + lumps;
    // By the track the land stays as the way was planned for it.
    let free = rise(30.0, 130.0, n.far);
    // Gullies run down what is steep, and cut its walls apart.
    let gully = (ridged(at / 120.0 + 21.0, 4) - 0.5).max(0.0);
    let whole = whole - gully * gully * 95.0 * free * rise(20.0, 120.0, whole);
    whole + (walled(whole, at) - whole) * free
}

/// Limestone: what climbs evenly becomes walls with ledges between, and the scree that fell
/// from each at its foot. `h`: metres above the way.
///
/// ```text
///            ╱‾‾   ledge
///           ▕      wall: `WALL` of a bed's height in little of its breadth
///      __╱╱‾       scree
/// ```
fn walled(h: f32, at: Vec2) -> f32 {
    const WALL: f32 = 0.7;
    /// Where in a bed the wall stands.
    const FROM: f32 = 0.66;
    const TO: f32 = 0.93;
    let much = 0.9 * rise(0.34, 0.6, noise(at / 270.0 + 7.0));
    if much <= 0.0 {
        return h;
    }
    let tall = 62.0 + 60.0 * noise(at / 700.0 + 3.0);
    // Beds that lie aslant and are thrown against each other.
    let beds = h / tall + 2.6 * rolling(at / 430.0, 3) + 0.12 * ridged(at / 71.0, 2);
    let (bed, share) = (beds.floor(), beds - beds.floor());
    let wall = rise(FROM, TO, share);
    let steps = (bed + (1.0 - WALL) * share + WALL * wall - beds) * tall;
    h + steps * much
}

/// The height of the ground at `at`.
pub fn height(way: &Way, at: Vec2) -> f32 {
    let n = way.near(at);
    let level = n.around.height - BED;
    let mut h = level + shaped(&n, at);

    for peak in &way.peaks {
        let r = peak.at.distance(at) / peak.reach;
        if r >= 1.6 {
            continue;
        }
        // Spurs run down from the summit, gullies between them: by the way out from the
        // middle, so they close round the back.
        let out = (at - peak.at).normalize_or(Vec2::X);
        let spur = ridged(out * 2.3 + peak.at / 97.0 + r * 0.5, 3) - 0.4;
        let flutes = ridged(out * 7.0 + r * 0.7 + 31.0, 3) - 0.45;
        let r = r * (0.82 + 0.45 * rolling(at / 17.0, 4)) * (1.0 - 0.38 * spur * rise(0.0, 0.3, r));
        let cone = peak.top - (peak.top - level + 90.0) * r.max(0.0).powf(0.8);
        let crags = (ridged(at / 13.0, 4) - 0.4) * 11.0 + flutes * 0.1 * peak.reach;
        // The summit is broken too, a little less.
        let teeth = (ridged(at / 21.0 + 5.0, 4) - 0.55) * 22.0 * (1.0 - rise(0.1, 0.4, r));
        let rock = cone + crags * rise(0.04, 0.2, r) + teeth;
        // Two walls, one on the other.
        let tall = (peak.top - level) * 0.5;
        let beds = (rock - level) / tall + 0.25 * rolling(at / 60.0, 2);
        let share = beds - beds.floor();
        let steps = 0.65 * (rise(0.35, 0.85, share) - share) * tall;
        h = h.max(rock + steps);
    }

    // The valley under a bridge.
    let valley = n.deck * (1.0 - rise(50.0, 220.0, n.far));
    h -= valley * (h - (level - GORGE - 14.0 * ridged(at / 40.0, 4))).max(0.0);
    // A leap: the land breaks off and goes on.
    let ragged = (rolling(at / 9.0, 4) - 0.3).max(0.0) * rise(2.5, 12.0, n.far);
    let gone = rise(0.35, 0.85, n.air - ragged * 0.6) * (1.0 - rise(80.0, 230.0, n.far));
    h -= gone * (GAP + 22.0 * ridged(at / 26.0, 4));

    // The bed, cut or heaped up; where there is none, the land stays as it is.
    let bed = n.rail - BED;
    let solid = 1.0 - n.deck.max(n.air).min(1.0);
    let flat = (1.0 - rise(FLAT, FLAT + SHOULDER, n.far)) * solid;
    h += (bed - h) * flat;
    // Whatever the rest says: nothing of the ground stands above the bed by the track.
    if n.far < FLAT {
        h = h.min(bed);
    }
    h
}

/// Patches of growth: a noise `size` metres wide, filled where it is above `from`.
#[derive(Clone, Copy, Debug)]
struct Patch {
    size: f32,
    from: f32,
    seed: f32,
}

fn thick(spot: Spot, patch: Patch) -> f32 {
    let n = noise(vec2(spot.at.x, spot.at.z) / patch.size + patch.seed);
    rise(patch.from - 0.08, patch.from + 0.08, n)
}

fn level_ground(s: Spot, from: f32, to: f32) -> f32 {
    1.0 - rise(from, to, s.slope)
}

/// Nothing above this many metres (snow).
const TREE_LINE: [f32; 2] = [190.0, 260.0];

fn grass(s: Spot) -> f32 {
    level_ground(s, 0.25, 0.4) * (1.0 - rise(170.0, 230.0, s.at.y))
}

fn wooded(s: Spot) -> f32 {
    let patch = Patch {
        size: 74.0,
        from: 0.47,
        seed: 11.0,
    };
    (thick(s, patch) + 0.05)
        * level_ground(s, 0.3, 0.44)
        * (1.0 - rise(TREE_LINE[0], TREE_LINE[1], s.at.y))
}

/// How many of the trees are larches: groups of them, and more towards the tree line.
fn golden(s: Spot) -> f32 {
    let patch = Patch {
        size: 38.0,
        from: 0.66 - 0.1 * rise(40.0, TREE_LINE[0], s.at.y),
        seed: 29.0,
    };
    0.08 + 0.62 * thick(s, patch)
}

fn fir(s: Spot) -> f32 {
    wooded(s) * (1.0 - golden(s))
}

fn larch(s: Spot) -> f32 {
    wooded(s) * golden(s)
}

fn shrub(s: Spot) -> f32 {
    let patch = Patch {
        size: 11.0,
        from: 0.66,
        seed: 2.0,
    };
    thick(s, patch) * level_ground(s, 0.3, 0.5) * (1.0 - rise(180.0, 240.0, s.at.y))
}

fn flower(s: Spot) -> f32 {
    let patch = Patch {
        size: 7.0,
        from: 0.58,
        seed: 4.0,
    };
    grass(s) * thick(s, patch) * 0.8
}

fn plants() -> Vec<Plant> {
    let plant = |form, sizes: [f32; 3], colour: [f32; 3], stem: [f32; 3], grows| Plant {
        form,
        apart: sizes[0],
        tall: sizes[1],
        reach: sizes[2],
        colour: Vec3::from_array(colour),
        stem: Vec3::from_array(stem),
        grows,
    };
    let (bark, stalk) = ([0.05, 0.04, 0.034], [0.05, 0.13, 0.025]);
    vec![
        plant(
            Form::Grass,
            [0.27, 0.36, 55.0],
            [0.27, 0.25, 0.07],
            stalk,
            grass,
        ),
        plant(
            Form::Flower,
            [0.45, 0.32, 50.0],
            [0.5, 0.3, 0.62],
            stalk,
            flower,
        ),
        plant(
            Form::Conifer,
            [5.4, 11.0, 1100.0],
            [0.03, 0.06, 0.03],
            bark,
            fir,
        ),
        plant(
            Form::Conifer,
            [5.4, 11.5, 1100.0],
            [0.42, 0.25, 0.045],
            bark,
            larch,
        ),
        plant(
            Form::Bush,
            [2.6, 0.8, 100.0],
            [0.15, 0.15, 0.045],
            bark,
            shrub,
        ),
    ]
}

/// Metres off the track that a plant of `form` keeps; by the window, trees keep a little
/// more, so that the view stays open.
fn keeps(form: Form, at: Vec2, way: &Way) -> bool {
    let reach = match form {
        Form::Conifer | Form::Broadleaf => 20.0,
        Form::Bush => 7.0,
        _ => 2.9,
    };
    way.clear(at) < reach
}

pub fn land(way: &Arc<Way>) -> Land {
    let (heights, clearing) = (way.clone(), way.clone());
    Land::roaming(CELL, SIGHT, move |at| height(&heights, at), plants())
        .cleared(move |at, form| keeps(form, at, &clearing))
}

/// A place on the map as a point of the ground.
pub fn ground(way: &Way, at: Vec2) -> Vec3 {
    vec3(at.x, height(way, at), at.y)
}
