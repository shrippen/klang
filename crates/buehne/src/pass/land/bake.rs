//! A land's maps for the card: its heights, and how it lies (normal, hollows, woods).

use glam::Vec2;

use crate::land::{Land, rows, texel::texel};

/// The texel of the sample at column `x`, row `z`.
fn sampled(land: &Land, x: u32, z: u32) -> [u8; 4] {
    let h =
        |dx: i32, dz: i32| land.sample(x.saturating_add_signed(dx), z.saturating_add_signed(dz));
    let at = Vec2::new(x as f32, z as f32) * land.cell() - land.half();
    texel(h, land.cell(), at, land.plants())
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
        (0..side).flat_map(|x| sampled(land, x, z)).collect()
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
