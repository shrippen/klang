//! One texel of the map of how the land lies: normal, hollow and woods.

use glam::{Vec2, Vec3};

use super::{Plant, Spot};

/// Samples around a place that say whether it lies in a dip, and how many metres of
/// difference make it a full one, per metre of that way.
const DIP_STEPS: i32 = 4;
const DIP_DEPTH: f32 = 0.25;
/// How far from a sample its texel reads.
pub(crate) const STENCIL: i32 = DIP_STEPS;

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The share of places at `spot` that trees take.
fn cover(plants: &[Plant], spot: Spot) -> f32 {
    let trees = plants.iter().filter(|p| p.form.tree());
    trees.fold(0.0, |most, p| most.max((p.grows)(spot)))
}

/// Normal x and z, hollow and cover of the sample at `at`; `h(dx, dz)` is the height that
/// many samples of `cell` metres from it.
pub(crate) fn texel(h: impl Fn(i32, i32) -> f32, cell: f32, at: Vec2, plants: &[Plant]) -> [u8; 4] {
    let (here, step) = (h(0, 0), DIP_STEPS);
    let normal =
        Vec3::new(h(-1, 0) - h(1, 0), 2.0 * cell, h(0, -1) - h(0, 1)).normalize_or(Vec3::Y);
    let about = (h(-step, 0) + h(step, 0) + h(0, -step) + h(0, step)) * 0.25;
    let dip = (about - here) / (cell * step as f32 * DIP_DEPTH);
    let spot = Spot {
        at: Vec3::new(at.x, here, at.y),
        slope: 1.0 - normal.y,
    };
    [
        byte(normal.x * 0.5 + 0.5),
        byte(normal.z * 0.5 + 0.5),
        byte(dip * 0.5 + 0.5),
        byte(cover(plants, spot)),
    ]
}
