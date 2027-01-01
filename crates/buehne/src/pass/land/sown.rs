//! A roaming land's tiles are sown on its threads: asked for nearest first, a few at a
//! time, and taken to the card when they come back.
//!
//! ```text
//!  gather ──wants──► ask (≤ ASKED_AT_ONCE) ──errand──► sow ──► `done` ──take──► tiles
//! ```
//! Their heights are worked out from the land's function on the samples of its finest
//! level, not from the maps: the same places, however far the maps have come.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use glam::{Vec2, Vec3};

use super::roam::{Place, sow_by};
use crate::land::wander::{Core, between};
use crate::land::{Plant, Spot};

/// A kind and its square.
pub type TileKey = (usize, i32, i32);
/// Tiles on the threads at once: enough to keep them busy.
const ASKED_AT_ONCE: usize = 24;
/// Tiles taken to the card in one frame.
const TAKEN: usize = 24;

/// A sown tile.
pub struct Sown {
    pub key: TileKey,
    pub places: Vec<Place>,
    /// Lowest and highest ground among them.
    pub heights: [f32; 2],
    /// The land has changed under it since it was asked for.
    pub stale: bool,
}

/// Heights a spot asks the land for: its own and four around it, three samples each.
const SPOT_ASKS: usize = 15;

/// Whether a wanted tile is to be drawn in this frame, or soon.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Now,
    Ahead,
}

/// A tile that gathering misses.
struct Want {
    far: f32,
    key: TileKey,
    size: f32,
}

#[derive(Default)]
pub struct Sowing {
    done: Arc<Mutex<Vec<Sown>>>,
    /// The tiles on the threads, and the changes of the land before each was asked.
    asked: BTreeMap<TileKey, usize>,
    wants: Vec<Want>,
    /// A tile to be drawn in this frame is missing or out of date.
    lacking: bool,
    /// The changes of the land seen.
    seen: usize,
    /// Those not yet looked at by all: from `first` on.
    changes: Vec<[Vec2; 2]>,
    first: usize,
}

/// The spots of the square of `size` from `low` for about `places` of them, from samples
/// `cell` metres apart: all of the square's worked out at once, where they are fewer than
/// the spots would ask for one by one.
fn ground(core: &Core, (low, size): (Vec2, f32), places: usize) -> impl Fn(Vec2) -> Spot {
    let cell = core.cell();
    // Two samples of room: the normal looks a sample about.
    let from = (low / cell).floor() - 2.0;
    let wide = (size / cell).ceil() as usize + 6;
    let heights = (places * SPOT_ASKS >= wide * wide).then(|| -> Vec<f32> {
        (0..wide * wide)
            .map(|i| {
                let at = from + Vec2::new((i % wide) as f32, (i / wide) as f32);
                core.true_height(at * cell)
            })
            .collect()
    });
    let height = move |at: Vec2| {
        let p = at / cell;
        let i = p.floor();
        between(p - i, |dx, dz| {
            let sample = i + Vec2::new(dx as f32, dz as f32);
            let Some(heights) = &heights else {
                return core.true_height(sample * cell);
            };
            let local = sample - from;
            heights[local.y as usize * wide + local.x as usize]
        })
    };
    move |at| {
        let along = |way: Vec2| height(at + way * cell) - height(at - way * cell);
        let normal = Vec3::new(-along(Vec2::X), 2.0 * cell, -along(Vec2::Y)).normalize_or(Vec3::Y);
        Spot {
            at: Vec3::new(at.x, height(at), at.y),
            slope: 1.0 - normal.y,
        }
    }
}

impl Sowing {
    /// The squares the land has changed in since the last call.
    pub fn changed(&mut self, core: &Core) -> &[[Vec2; 2]] {
        let (new, all) = core.changes_since(self.seen);
        let old = self.seen - self.first;
        self.seen = all;
        self.changes.extend(new);
        &self.changes[old..]
    }

    /// This tile, `far` metres away, is missing or out of date.
    pub fn want(&mut self, key: TileKey, far: f32, size: f32, need: Need) {
        self.lacking |= need == Need::Now;
        if !self.asked.contains_key(&key) {
            self.wants.push(Want { far, key, size });
        }
    }

    /// Asks the threads for the nearest of the tiles wanted this frame; whether every tile
    /// to be drawn in it was there.
    pub fn ask(&mut self, core: &Core, plants: &[Plant]) -> bool {
        let mut wants = std::mem::take(&mut self.wants);
        let room = ASKED_AT_ONCE.saturating_sub(self.asked.len());
        wants.sort_by(|a, b| a.far.total_cmp(&b.far));
        for Want { key, size, .. } in wants.into_iter().take(room) {
            let (kind, x, z) = key;
            let (plant, done) = (plants[kind], self.done.clone());
            self.asked.insert(key, self.seen);
            core.errand(Box::new(move |core| {
                let low = Vec2::new(x as f32, z as f32) * size;
                let places = (size / plant.apart.max(0.05)).powi(2) as usize;
                let spot = ground(core, (low, size), places);
                let (mut places, heights) = sow_by(kind, &plant, (low, size), f32::INFINITY, spot);
                places.retain(|place| !core.cleared(place.at, plant.form));
                let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                done.push(Sown {
                    key,
                    places,
                    heights,
                    stale: false,
                });
            }));
        }
        !std::mem::take(&mut self.lacking)
    }

    /// Some of the tiles that have come back. `reaches` says whether a change touches one.
    pub fn take(&mut self, reaches: impl Fn(TileKey, [Vec2; 2]) -> bool) -> Vec<Sown> {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        let many = done.len().min(TAKEN);
        let mut taken: Vec<Sown> = done.drain(..many).collect();
        drop(done);
        for sown in &mut taken {
            let seen = self.asked.remove(&sown.key).unwrap_or(self.seen);
            let since = &self.changes[seen - self.first..];
            sown.stale = since.iter().any(|&rect| reaches(sown.key, rect));
        }
        // Changes that nothing on its way began before are looked at by none.
        let oldest = self.asked.values().copied().min().unwrap_or(self.seen);
        self.changes.drain(..oldest - self.first);
        self.first = oldest;
        taken
    }
}
