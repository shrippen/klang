//! What of a land the eyes need this frame: its nodes of ground and its tiles of plants.
//! Chosen on the processor, once for all eyes: a few hundred boxes are no work, and the
//! places of a tile are worked out once and then lie on the card.
//!
//! ```text
//!   ┌───────────────┐   a node nearer than its finer level reaches is cut in four,
//!   │       ┌───┬───┤   so the squares grow away from the eye; morphing in the shader
//!   │       ├─┬─┼───┤   closes the steps between them
//!   │       └─┴─┴───┤
//!   └───────────────┘
//! ```

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::land::{Land, NODE, Plant, Spot};

/// The finest level reaches this many times its node's size: enough for no cracks.
pub const RANGE: f32 = 7.2;

/// The place of one plant: `Sprig::place` in `plant.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Place {
    pub at: Vec2,
    pub rank: f32,
    pub seed: f32,
}

/// What any eye may see: the sides of their views, and the waters that mirror into them.
pub struct Sight {
    sides: Vec<[Vec4; 5]>,
    mirrors: Vec<f32>,
}

impl Sight {
    pub fn new(views: &[Mat4], mirrors: &[f32]) -> Self {
        let sides = views.iter().map(|m| {
            let w = m.row(3);
            [w + m.row(0), w - m.row(0), w + m.row(1), w - m.row(1), w]
        });
        Self {
            sides: sides.collect(),
            mirrors: mirrors.to_vec(),
        }
    }

    fn inside(&self, low: Vec3, high: Vec3) -> bool {
        self.sides.iter().any(|sides| {
            sides.iter().all(|side| {
                // The corner of the box farthest to the side's inner face.
                let x = if side.x > 0.0 { high.x } else { low.x };
                let y = if side.y > 0.0 { high.y } else { low.y };
                let z = if side.z > 0.0 { high.z } else { low.z };
                side.x * x + side.y * y + side.z * z + side.w >= 0.0
            })
        })
    }

    /// Whether the box from `low` to `high` is seen, straight or in a water.
    pub fn sees(&self, low: Vec3, high: Vec3) -> bool {
        let mirrored = |&level: &f32| {
            let low_ = Vec3::new(low.x, 2.0 * level - high.y, low.z);
            let high_ = Vec3::new(high.x, 2.0 * level - low.y, high.z);
            self.inside(low_, high_)
        };
        self.inside(low, high) || self.mirrors.iter().any(mirrored)
    }
}

/// Metres along the ground from `head` to the square from `low` to `high`.
pub fn away(head: Vec2, low: Vec2, high: Vec2) -> f32 {
    head.distance(head.clamp(low, high))
}

/// The lowest and highest ground of every node, level by level from the finest.
pub struct Relief {
    levels: Vec<Vec<[f32; 2]>>,
}

impl Relief {
    pub fn new(land: &Land) -> Self {
        let most = (land.side() - 1) / NODE;
        let finest = (0..most * most).map(|i| {
            let (x0, z0) = (i % most * NODE, i / most * NODE);
            let samples =
                (0..=NODE).flat_map(|z| (0..=NODE).map(move |x| land.sample(x0 + x, z0 + z)));
            samples.fold([f32::MAX, f32::MIN], |[lo, hi], h| [lo.min(h), hi.max(h)])
        });
        let mut levels = vec![finest.collect::<Vec<_>>()];
        let mut wide = most as usize;
        while wide > 1 {
            let fine = &levels[levels.len() - 1];
            let half = wide / 2;
            let coarse = (0..half * half).map(|i| {
                let first = i / half * 2 * wide + i % half * 2;
                let four = [first, first + 1, first + wide, first + wide + 1];
                four.iter().fold([f32::MAX, f32::MIN], |[lo, hi], &k| {
                    [lo.min(fine[k][0]), hi.max(fine[k][1])]
                })
            });
            let coarse = coarse.collect();
            levels.push(coarse);
            wide = half;
        }
        Self { levels }
    }

    /// The coarsest level: one node over all.
    pub fn top(&self) -> u32 {
        self.levels.len() as u32 - 1
    }
}

/// A walk down the nodes.
pub struct Walk<'a, F: Fn(Vec3, Vec3) -> bool> {
    pub land: &'a Land,
    pub relief: &'a Relief,
    pub head: Vec2,
    /// The finest level drawn.
    pub base: u32,
    pub wanted: F,
}

impl<F: Fn(Vec3, Vec3) -> bool> Walk<'_, F> {
    /// Adds the nodes under (`x`, `z`) of `level` as (first corner x, z, level, 0).
    pub fn nodes(&self, level: u32, x: u32, z: u32, out: &mut Vec<[f32; 4]>) {
        let size = self.land.cell() * (NODE << level) as f32;
        let low = Vec2::new(x as f32, z as f32) * size - self.land.half();
        let wide = 1usize << (self.relief.top() - level);
        let [lo, hi] = self.relief.levels[level as usize][z as usize * wide + x as usize];
        let box_low = Vec3::new(low.x, lo, low.y);
        let box_high = Vec3::new(low.x + size, hi, low.y + size);
        if !(self.wanted)(box_low, box_high) {
            return;
        }
        let fine = RANGE * self.land.cell() * NODE as f32;
        let reach = fine * (1u32 << level) as f32 * 0.5;
        if level > self.base && away(self.head, low, low + size) < reach {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.nodes(level - 1, 2 * x + dx, 2 * z + dz, out);
            }
            return;
        }
        out.push([low.x, low.y, level as f32, 0.0]);
    }
}

/// A number 0..1 for the place `(x, z)` of kind `kind`, another for every `salt`.
fn chance(x: i32, z: i32, kind: usize, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (z as u32).wrapping_mul(0xd816_3841)
        ^ (kind as u32 + 1).wrapping_mul(0xcb1a_b31f)
        ^ salt.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// The places of kind `kind` in the square of `size` from `low`, by rank, and the lowest
/// and highest ground among them.
pub fn sow(
    land: &Land,
    kind: usize,
    plant: &Plant,
    low: Vec2,
    size: f32,
) -> (Vec<Place>, [f32; 2]) {
    let half = land.half();
    sow_by(kind, plant, (low, size), half, |at| land.spot(at))
}

/// As `sow`, on ground `half` metres to each side of the origin that `spot` knows.
pub fn sow_by(
    kind: usize,
    plant: &Plant,
    (low, size): (Vec2, f32),
    half: f32,
    spot_at: impl Fn(Vec2) -> Spot,
) -> (Vec<Place>, [f32; 2]) {
    let apart = plant.apart.max(0.05);
    let high = low + size;
    let (from, to) = ((low / apart).floor(), (high / apart).ceil());
    let mut places = Vec::new();
    let mut heights = [f32::MAX, f32::MIN];
    for z in from.y as i32..to.y as i32 {
        for x in from.x as i32..to.x as i32 {
            let off = |salt| 0.05 + 0.9 * chance(x, z, kind, salt);
            let at = Vec2::new(x as f32 + off(1), z as f32 + off(2)) * apart;
            // A place belongs to the one square it lies in.
            let ours = at.cmpge(low).all() && at.cmplt(high).all();
            if !ours || at.abs().max_element() > half {
                continue;
            }
            let spot = spot_at(at);
            if chance(x, z, kind, 3) >= (plant.grows)(spot) {
                continue;
            }
            heights = [heights[0].min(spot.at.y), heights[1].max(spot.at.y)];
            places.push(Place {
                at,
                rank: chance(x, z, kind, 4),
                seed: chance(x, z, kind, 5),
            });
        }
    }
    places.sort_by(|a, b| a.rank.total_cmp(&b.rank));
    (places, heights)
}

#[cfg(test)]
mod tests {
    use glam::vec2;

    use super::*;
    use crate::land::Form;

    fn walk(land: &Land, head: Vec2) -> Vec<[f32; 4]> {
        let relief = Relief::new(land);
        let walk = Walk {
            land,
            relief: &relief,
            head,
            base: 0,
            wanted: |_, _| true,
        };
        let mut out = Vec::new();
        walk.nodes(relief.top(), 0, 0, &mut out);
        out
    }

    /// Neighbours differ by one level at most: the morph can close only such steps.
    #[test]
    fn nodes_cover_the_land_and_neighbours_are_alike() {
        let land = Land::new(512.0, 1.0, |at| at.x * 0.01, Vec::new());
        for head in [vec2(0.0, 0.0), vec2(13.7, -400.2), vec2(900.0, 3.0)] {
            let nodes = walk(&land, head);
            let size = |n: &[f32; 4]| land.cell() * (NODE << n[2] as u32) as f32;
            let area: f32 = nodes.iter().map(|n| size(n) * size(n)).sum();
            assert!((area - 1024.0 * 1024.0).abs() < 1.0, "{area}");
            for a in &nodes {
                for b in &nodes {
                    let (sa, sb) = (size(a), size(b));
                    let touch = a[0] <= b[0] + sb
                        && b[0] <= a[0] + sa
                        && a[1] <= b[1] + sb
                        && b[1] <= a[1] + sa;
                    assert!(!touch || (a[2] - b[2]).abs() <= 1.0, "{head}: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn places_are_the_same_every_time_and_follow_the_rule() {
        let land = Land::new(64.0, 1.0, |_| 0.0, Vec::new());
        let plant = |grows: fn(Spot) -> f32| Plant {
            form: Form::Grass,
            apart: 0.5,
            tall: 1.0,
            reach: 10.0,
            colour: Vec3::ONE,
            stem: Vec3::ONE,
            grows,
        };
        let sown = |p: &Plant| sow(&land, 0, p, vec2(-8.0, -8.0), 16.0).0;
        let all = sown(&plant(|_| 1.0));
        assert_eq!(all.len(), 32 * 32);
        let again = sown(&plant(|_| 1.0));
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&all),
            bytemuck::cast_slice::<_, u8>(&again)
        );
        assert!(all.windows(2).all(|w| w[0].rank <= w[1].rank));
        let half = sown(&plant(|_| 0.5)).len();
        assert!((400..620).contains(&half), "{half}");
        assert!(
            sown(&plant(|s| f32::from(s.at.x > 0.0)))
                .iter()
                .all(|p| p.at.x > 0.0)
        );
    }
}
