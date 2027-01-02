//! Grain: what a surface looks like close up, as tiling maps worked out once when the stage
//! is built. A shader that asks noise for every pixel of rock pays for it in every frame and
//! glitters far off; a map is filtered by the card.
//!
//! ```text
//!  pattern(u, v) ─► height, tone ─► texel: slope right, slope up, tone, open
//!                                          (its normal)          (1 on top, 0 in a crack)
//! ```
//! In the shader: `grains` (a layer each, in the order of `Scene::grains`) and `grained`.

use glam::{Vec2, vec2};

use crate::land::rows;

/// Texels to a side, and its halvings.
pub(crate) const SIDE: u32 = 1024;
pub(crate) const LEVELS: u32 = SIDE.ilog2() + 1;
/// Texels about one that say how deep it lies.
const ABOUT: i32 = 14;

/// A pattern over a square that goes on at its edges, `u` and `v` 0..1.
#[derive(Clone, Copy)]
pub struct Grain {
    /// Height and tone there, about 0..1 each.
    pub pattern: fn(Vec2) -> [f32; 2],
    /// How many sides of the square the height spans: how steep the map's slopes are.
    pub deep: f32,
}

/// Repeats after `every` cells.
fn hash(x: i32, y: i32, every: [i32; 2], seed: u32) -> f32 {
    let (x, y) = (x.rem_euclid(every[0]) as u32, y.rem_euclid(every[1]) as u32);
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841);
    h ^= seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Soft noise of `cells` by `cells` over the square, 0..1.
pub fn soft(at: Vec2, cells: [i32; 2], seed: u32) -> f32 {
    let p = at * vec2(cells[0] as f32, cells[1] as f32);
    let (cell, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (cell.x as i32, cell.y as i32);
    let corner = |dx, dy| hash(x + dx, y + dy, cells, seed);
    let low = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * f.x;
    let high = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * f.x;
    low + (high - low) * f.y
}

/// `soft` again and again, each twice as fine and half as strong, 0..1.
pub fn rolling(at: Vec2, cells: [i32; 2], octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut share, mut all) = (0.0, 0.5, 0.0);
    for i in 0..octaves {
        sum += share * soft(at, cells.map(|c| c << i), seed + i);
        all += share;
        share *= 0.5;
    }
    sum / all
}

/// The pieces a surface is broken into: metres are cells here.
pub struct Piece {
    /// From the nearest crack, 0 in it.
    pub edge: f32,
    /// Its own numbers, 0..1.
    pub own: [f32; 2],
    /// From its middle.
    pub off: Vec2,
}

/// Cells around points scattered one to each of `cells` by `cells` squares.
pub fn piece(at: Vec2, cells: [i32; 2], seed: u32) -> Piece {
    let p = at * vec2(cells[0] as f32, cells[1] as f32);
    let base = p.floor();
    let mut near = [f32::MAX; 2];
    let (mut own, mut off) = ([0.0; 2], Vec2::ZERO);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (x, y) = (base.x as i32 + dx, base.y as i32 + dy);
            let spot = vec2(hash(x, y, cells, seed), hash(x, y, cells, seed + 1));
            let to = base + vec2(dx as f32, dy as f32) + 0.1 + spot * 0.8 - p;
            let d = to.length();
            if d < near[0] {
                near = [d, near[0]];
                own = [hash(x, y, cells, seed + 2), hash(x, y, cells, seed + 3)];
                off = -to;
            } else if d < near[1] {
                near[1] = d;
            }
        }
    }
    Piece {
        edge: near[1] - near[0],
        own,
        off,
    }
}

fn byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Means over squares of `2 * ABOUT + 1` texels: along rows, then along columns.
fn blurred(heights: &[f32]) -> Vec<f32> {
    let side = SIDE as i32;
    let at = |x: i32, y: i32| (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
    let along = |from: &[f32], step: [i32; 2]| -> Vec<f32> {
        rows(SIDE, |y| {
            let y = y as i32;
            let all = -ABOUT..=ABOUT;
            let many = (2 * ABOUT + 1) as f32;
            (0..side)
                .map(|x| {
                    let sum: f32 = all
                        .clone()
                        .map(|i| from[at(x + i * step[0], y + i * step[1])])
                        .sum();
                    sum / many
                })
                .collect()
        })
    };
    along(&along(heights, [1, 0]), [0, 1])
}

/// The bytes of every level, finest first.
pub(crate) fn baked(grain: &Grain) -> Vec<Vec<u8>> {
    let side = SIDE as i32;
    let values: Vec<[f32; 2]> = rows(SIDE, |y| {
        (0..SIDE)
            .map(|x| (grain.pattern)((vec2(x as f32, y as f32) + 0.5) / SIDE as f32))
            .collect()
    });
    let heights: Vec<f32> = values.iter().map(|v| v[0]).collect();
    let means = blurred(&heights);
    let at = |x: i32, y: i32| (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
    let steep = grain.deep * SIDE as f32 * 0.5;
    let finest: Vec<u8> = rows(SIDE, |y| {
        let y = y as i32;
        (0..side)
            .flat_map(|x| {
                let right = (heights[at(x + 1, y)] - heights[at(x - 1, y)]) * steep;
                let up = (heights[at(x, y + 1)] - heights[at(x, y - 1)]) * steep;
                let long = (1.0 + right * right + up * up).sqrt();
                let open = 0.75 + (heights[at(x, y)] - means[at(x, y)]) * 2.2;
                [
                    byte(0.5 - 0.5 * right / long),
                    byte(0.5 - 0.5 * up / long),
                    byte(values[at(x, y)][1]),
                    byte(open),
                ]
            })
            .collect()
    });

    let mut levels = vec![finest];
    for level in 1..LEVELS {
        let (wide, last) = ((SIDE >> level) as usize, &levels[level as usize - 1]);
        let texel = |i: usize| {
            let (x, y) = (i % wide * 2, i / wide * 2);
            let from = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            let from = from.map(|(x, y)| (y * wide * 2 + x) * 4);
            std::array::from_fn::<u8, 4, _>(|c| {
                let sum: u32 = from.iter().map(|&i| u32::from(last[i + c])).sum();
                ((sum + 2) / 4) as u8
            })
        };
        levels.push((0..wide * wide).flat_map(texel).collect());
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bumps(at: Vec2) -> [f32; 2] {
        let cells = [5, 9];
        [rolling(at, cells, 4, 3), piece(at, cells, 8).edge]
    }

    /// Where a tile ends the next begins: no step is higher there than inside.
    #[test]
    fn a_pattern_goes_on_at_its_edges() {
        for i in 0..200 {
            let v = i as f32 / 200.0;
            let step = 1e-4;
            for (a, b) in [
                (vec2(step, v), vec2(1.0 - step, v)),
                (vec2(v, step), vec2(v, 1.0 - step)),
            ] {
                let (a, b) = (bumps(a), bumps(b));
                for c in 0..2 {
                    assert!((a[c] - b[c]).abs() < 0.02, "{v}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_level_ground_is_level_at_every_size() {
        let levels = baked(&Grain {
            pattern: |_| [0.4, 0.6],
            deep: 0.1,
        });
        assert_eq!(levels.len(), LEVELS as usize);
        for level in levels {
            assert!(level.chunks(4).all(|t| t == [128, 128, 153, 191]));
        }
    }
}
