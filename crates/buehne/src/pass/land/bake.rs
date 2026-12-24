//! A land's maps for the card: its heights, and how it lies (normal, hollows, woods).

use glam::{Vec2, Vec3};

use crate::land::{Land, Spot, rows};

/// Samples around a place that say whether it lies in a dip, and how many metres of
/// difference make it a full one, per metre of that way.
const DIP_STEPS: u32 = 4;
const DIP_DEPTH: f32 = 0.25;

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The share of places at `spot` that trees take.
fn cover(land: &Land, spot: Spot) -> f32 {
    let trees = land.plants().iter().filter(|p| p.form.tree());
    trees.fold(0.0, |most, p| most.max((p.grows)(spot)))
}

/// Normal x and z, hollow and cover of the sample at column `x`, row `z`.
fn texel(land: &Land, x: u32, z: u32) -> [u8; 4] {
    let cell = land.cell();
    let h =
        |dx: i32, dz: i32| land.sample(x.saturating_add_signed(dx), z.saturating_add_signed(dz));
    let (here, step) = (h(0, 0), DIP_STEPS as i32);
    let normal =
        Vec3::new(h(-1, 0) - h(1, 0), 2.0 * cell, h(0, -1) - h(0, 1)).normalize_or(Vec3::Y);
    let about = (h(-step, 0) + h(step, 0) + h(0, -step) + h(0, step)) * 0.25;
    let dip = (about - here) / (cell * step as f32 * DIP_DEPTH);
    let at = Vec2::new(x as f32, z as f32) * cell - land.half();
    let spot = Spot {
        at: Vec3::new(at.x, here, at.y),
        slope: 1.0 - normal.y,
    };
    [
        byte(normal.x * 0.5 + 0.5),
        byte(normal.z * 0.5 + 0.5),
        byte(dip * 0.5 + 0.5),
        byte(cover(land, spot)),
    ]
}

/// Each texel the mean of four, `wide` texels to a side before.
fn halved(texels: &[u8], wide: usize) -> Vec<u8> {
    let half = (wide / 2).max(1);
    let mut out = Vec::with_capacity(half * half * 4);
    for z in 0..half {
        for x in 0..half {
            for c in 0..4 {
                let at = |dx: usize, dz: usize| {
                    u16::from(texels[((2 * z + dz) * wide + 2 * x + dx) * 4 + c])
                };
                let sum = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    out
}

/// The map of how the land lies, each level half as fine as the one before.
pub fn lie(land: &Land) -> Vec<Vec<u8>> {
    let side = land.side();
    let finest = rows(side, |z| {
        (0..side).flat_map(|x| texel(land, x, z)).collect()
    });
    let mut levels = vec![finest];
    let mut wide = land.side() as usize;
    while wide > 1 {
        let next = halved(&levels[levels.len() - 1], wide);
        levels.push(next);
        wide /= 2;
    }
    levels
}
