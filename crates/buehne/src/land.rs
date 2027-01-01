//! A scene's land and what grows on it (`Scene::land`). The scene's WGSL says what the ground
//! is made of, how the wind goes and what plants shine (`shaders/land.wgsl`).
//!
//! ```text
//!  height(x, z) ──once──► map of heights ──┬──► Land::height (to put things on it)
//!                                          ├──► the card: nodes of ground, fine near the eye
//!  Plant { grows(spot) } ──tile by tile──► places of plants, ranked, thinned far off
//! ```
//! A `roaming` land has no edge: its maps follow the eye (`wander.rs`).

pub(crate) mod texel;
pub(crate) mod wander;

use std::sync::Arc;

use glam::{IVec2, Vec2, Vec3};

use self::wander::{Core, Wander};

/// Kinds of plants a land has at most.
pub const PLANTS: usize = 8;
/// Quads to a side of a node of ground: the smallest piece drawn.
pub(crate) const NODE: u32 = 16;
/// The most times the map is halved: 2049 samples to a side.
const MOST_LEVELS: u32 = 7;

/// The shape of a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A tuft of blades.
    Grass,
    /// A stem with a head of petals.
    Flower,
    /// Arching fronds with leaflets.
    Fern,
    /// A few large, broad leaves.
    Leaves,
    Bush,
    Conifer,
    Broadleaf,
}

impl Form {
    /// Trees: they are seen far off, in mirrors, and make the far ground a forest.
    pub(crate) fn tree(self) -> bool {
        matches!(self, Self::Conifer | Self::Broadleaf)
    }

    /// Low things: thinned out far off and by quality, and throwing no shadow.
    pub(crate) fn low(self) -> bool {
        matches!(self, Self::Grass | Self::Flower)
    }
}

/// A place on the ground, as a plant's rule sees it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec3,
    /// 0 level ground, 1 a wall.
    pub slope: f32,
}

/// One kind of plant and where it grows.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub form: Form,
    /// Metres between places where it grows as thick as it can.
    pub apart: f32,
    /// Metres high, give or take a third.
    pub tall: f32,
    /// Metres from the eye up to which it is drawn at the finest quality.
    pub reach: f32,
    /// Of leaves, blades and petals (linear).
    pub colour: Vec3,
    /// Of stems and trunks.
    pub stem: Vec3,
    /// Share of the places at `spot` that are taken, 0..1.
    pub grows: fn(Spot) -> f32,
}

/// The rows `0..side` of a map, one after the other, worked out on all cores: a map of
/// some million places takes seconds on one.
pub(crate) fn rows<T: Send>(side: u32, row: impl Fn(u32) -> Vec<T> + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let share = side.div_ceil(cores.max(1)).max(1);
    let row = &row;
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..side)
            .step_by(share as usize)
            .map(|from| {
                let to = (from + share).min(side);
                scope.spawn(move || (from..to).flat_map(row).collect::<Vec<_>>())
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| {
                part.join()
                    .unwrap_or_else(|why| std::panic::resume_unwind(why))
            })
            .collect()
    })
}

/// Ground over a square around the origin, or one that wanders with the eye, and its plants.
#[derive(Clone, Debug)]
pub struct Land {
    half: f32,
    /// Samples to a side, and metres between two.
    side: u32,
    cell: f32,
    heights: Arc<[f32]>,
    plants: Vec<Plant>,
    /// Some: no square, but maps that follow the eye; `side` and `heights` are empty then.
    wander: Option<Arc<Wander>>,
}

impl Land {
    /// `height(x, z)` over `half` metres to each side of the origin, sampled once, about
    /// every `cell` metres. At most `PLANTS` kinds of `plants`.
    pub fn new(
        half: f32,
        cell: f32,
        height: impl Fn(Vec2) -> f32 + Sync,
        plants: Vec<Plant>,
    ) -> Self {
        let half = half.max(1.0);
        let nodes = 2.0 * half / (cell.max(0.05) * NODE as f32);
        let levels = (nodes.log2().ceil().max(0.0) as u32).min(MOST_LEVELS);
        let quads = NODE << levels;
        let side = quads + 1;
        let cell = 2.0 * half / quads as f32;
        let heights = rows(side, |z| {
            (0..side)
                .map(|x| {
                    let h = height(Vec2::new(x as f32, z as f32) * cell - half);
                    if h.is_finite() { h } else { 0.0 }
                })
                .collect()
        })
        .into();
        let mut plants = plants;
        plants.truncate(PLANTS);
        Self {
            half,
            side,
            cell,
            heights,
            plants,
            wander: None,
        }
    }

    /// Ground without edge: `height(x, z)` wherever the eye goes, sampled every `cell`
    /// metres near it and coarser farther off, up to `sight` metres away. It is computed
    /// on threads of its own, ahead of the drawing, which never waits for it: after a jump
    /// the land shows roughly first. At most `PLANTS` kinds of `plants`.
    pub fn roaming(
        cell: f32,
        sight: f32,
        height: impl Fn(Vec2) -> f32 + Send + Sync + 'static,
        mut plants: Vec<Plant>,
    ) -> Self {
        plants.truncate(PLANTS);
        let core = Core::new(cell, sight, Box::new(height), plants.clone());
        Self {
            half: f32::INFINITY,
            side: 0,
            cell: core.cell(),
            heights: Arc::from([]),
            plants,
            wander: Some(Arc::new(Wander::new(core))),
        }
    }

    /// No plant stands where `clearing` says so: off a road, say. On a roaming land only.
    pub fn cleared(self, clearing: impl Fn(Vec2, Form) -> bool + Send + Sync + 'static) -> Self {
        if let Some(wander) = &self.wander {
            wander.core.clear(Box::new(clearing));
        }
        self
    }

    /// The function of a roaming land now says otherwise from `low` to `high` (x and z)
    /// than it did, as when a way is laid further: that is computed anew. What was there
    /// stays until then.
    pub fn changed(&self, low: Vec2, high: Vec2) {
        if let Some(wander) = &self.wander {
            wander.core.changed(low, high);
        }
    }

    /// From now on pictures are drawn with `origin` (metres of the world) as their zero:
    /// views, suns and things are given relative to it, so that far out f32 stays fine.
    /// The land's own places (`height`, `changed`, `follow`, plants) stay those of the
    /// world. A multiple of 512 suits any land of 1 m cells. On a roaming land only.
    pub fn shift(&self, origin: IVec2) {
        if let Some(wander) = &self.wander {
            wander.core.shift(origin);
        }
    }

    /// Computes the surroundings of `at` before the eye is there; drawing does the same
    /// for the eye's place.
    pub fn follow(&self, at: Vec2) {
        if let Some(wander) = &self.wander {
            wander.core.follow(at);
        }
    }

    /// Whether the last picture drawn of it had all in sight, as the land stands.
    pub fn complete(&self) -> bool {
        self.wander.as_ref().is_none_or(|w| w.core.complete())
    }

    pub(crate) fn wander(&self) -> Option<&Arc<Core>> {
        self.wander.as_ref().map(|w| &w.core)
    }

    /// The height of the ground at `(x, z)`, as it is drawn near the eye.
    pub fn height(&self, at: Vec2) -> f32 {
        if let Some(wander) = &self.wander {
            return wander.core.height(at);
        }
        let most = (self.side - 1) as f32;
        let p = ((at + self.half) / self.cell).clamp(Vec2::ZERO, Vec2::splat(most));
        let corner = p.floor().min(Vec2::splat(most - 1.0));
        let f = p - corner;
        let (x, z) = (corner.x as u32, corner.y as u32);
        let h = |dx: u32, dz: u32| self.sample(x + dx, z + dz);
        wander::between(f, |dx, dz| h(dx as u32, dz as u32))
    }

    /// The sample at column `x`, row `z`; beyond the edge, the edge's.
    pub(crate) fn sample(&self, x: u32, z: u32) -> f32 {
        let last = self.side - 1;
        self.heights[(z.min(last) * self.side + x.min(last)) as usize]
    }

    /// The ground's normal at `(x, z)`.
    pub(crate) fn normal(&self, at: Vec2) -> Vec3 {
        let step = self.cell;
        let along = |way: Vec2| self.height(at + way * step) - self.height(at - way * step);
        Vec3::new(-along(Vec2::X), 2.0 * step, -along(Vec2::Y)).normalize_or(Vec3::Y)
    }

    pub(crate) fn spot(&self, at: Vec2) -> Spot {
        Spot {
            at: Vec3::new(at.x, self.height(at), at.y),
            slope: 1.0 - self.normal(at).y,
        }
    }

    pub(crate) fn half(&self) -> f32 {
        self.half
    }

    pub(crate) fn side(&self) -> u32 {
        self.side
    }

    pub(crate) fn cell(&self) -> f32 {
        self.cell
    }

    pub(crate) fn heights(&self) -> &[f32] {
        &self.heights
    }

    pub(crate) fn plants(&self) -> &[Plant] {
        &self.plants
    }
}

#[cfg(test)]
mod tests {
    use glam::vec2;

    use super::*;

    #[test]
    fn a_slope_is_as_high_as_its_function_says() {
        let land = Land::new(64.0, 1.0, |at| at.x * 0.5 + at.y * 0.25, Vec::new());
        for at in [vec2(0.3, 0.7), vec2(-20.6, 11.2), vec2(63.0, -64.0)] {
            let want = at.x * 0.5 + at.y * 0.25;
            assert!((land.height(at) - want).abs() < 1e-3, "{at}");
        }
        assert!((land.height(vec2(900.0, 0.0)) - 32.0).abs() < 1e-3);
        assert!(land.cell() <= 1.0 && (land.side() - 1).is_power_of_two());
    }
}
