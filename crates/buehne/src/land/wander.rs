//! A wandering land's maps on the processor: for every level a square window of chunks
//! around the eye, computed on threads of their own, never on the caller's.
//!
//! ```text
//!  level 0  ▦        each level has `ACROSS`² chunks of `CHUNK`² samples, twice as far
//!  level 1  ▦▦       apart as the level before. A chunk keeps its place in the world and
//!  level 2  ▦▦▦▦     lies in the slot its key wraps to: when the eye moves, only the slots
//!            ▲       at the far side get new keys, so only new strips are computed.
//!           eye
//! ```

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

use glam::{IVec2, Vec2};

use super::{Form, Plant, texel};

/// Samples to a side of a level's window; a power of two, for textures that wrap.
pub(crate) const WIDE: u32 = 512;
/// Samples to a side of a chunk: two nodes of ground.
pub(crate) const CHUNK: i32 = 32;
/// Chunks to a side of a window.
pub(crate) const ACROSS: i32 = WIDE as i32 / CHUNK;
/// Chunks of one level.
pub(crate) const SLOTS: usize = (ACROSS * ACROSS) as usize;
/// The most levels: 1 m samples then reach 480 km.
pub(crate) const MOST_LEVELS: u32 = 12;
/// Samples to a side of a chunk's heights: its far edge is the next one's first.
pub(crate) const EDGE: usize = CHUNK as usize + 1;
/// Samples beyond a chunk that its normals and hollows need.
const STENCIL: i32 = texel::STENCIL;
/// Chunks from the window's middle that the ground of a level is drawn from: its reach of
/// 115 samples, the node beyond and half a chunk the eye is off the middle.
pub(crate) const NEAR_RING: i32 = 6;
/// Half a window minus half a chunk the eye is off its middle, in samples.
const SEEN: f32 = ((ACROSS / 2 - 1) * CHUNK + CHUNK / 2) as f32;
const MOST_WORKERS: usize = 3;

/// A chunk's place in its level: samples `key * CHUNK ..`.
pub(crate) type Key = IVec2;
type Height = dyn Fn(Vec2) -> f32 + Send + Sync;
/// Says of a place and a plant's form that none stands there.
type Clearing = dyn Fn(Vec2, Form) -> bool + Send + Sync;
/// Work that is not a map, done between the maps near the eye and those far off.
type Errand = Box<dyn FnOnce(&Core) + Send>;

/// The samples of one chunk.
pub(crate) struct Chunk {
    /// `EDGE`² heights.
    pub heights: Box<[f32]>,
    /// `CHUNK`² texels of the map of how the land lies (`texel`).
    pub lie: Box<[u8]>,
    /// Lowest and highest ground of its four nodes: (0, 0), (1, 0), (0, 1), (1, 1).
    pub bounds: [[f32; 2]; 4],
}

struct Held {
    key: Key,
    chunk: Arc<Chunk>,
    /// The land has changed under it: it serves until its successor is there.
    stale: bool,
}

/// What a worker does next.
enum Job {
    Map {
        level: u32,
        key: Key,
        /// Changes of the land before it was begun.
        seen: usize,
    },
    Errand(Errand),
}

#[derive(Default)]
struct State {
    head: Option<Vec2>,
    /// Where the pictures' zero lies in the world, metres.
    origin: IVec2,
    /// `SLOTS` for each level.
    held: Vec<Option<Held>>,
    /// What is being computed into each slot.
    busy: Vec<Option<Key>>,
    errands: VecDeque<Errand>,
    /// Rectangles of the land that have changed, ever.
    changes: Vec<[Vec2; 2]>,
    closed: bool,
}

pub(crate) struct Core {
    cell: f32,
    sight: f32,
    levels: u32,
    height: Box<Height>,
    plants: Vec<Plant>,
    clearing: OnceLock<Box<Clearing>>,
    state: Mutex<State>,
    wake: Condvar,
    /// The last frame drawn had all in sight.
    complete: AtomicBool,
}

/// The chunk in whose window the eye at `head` has level `level` of `size` metres a sample.
fn middle(head: Vec2, size: f32) -> Key {
    (head / (size * CHUNK as f32)).round().as_ivec2()
}

/// The slot of `key` within its level.
pub(crate) fn slot(key: Key) -> usize {
    (key.y.rem_euclid(ACROSS) * ACROSS + key.x.rem_euclid(ACROSS)) as usize
}

/// The chunks of the window around `middle`, each with its ring from there: 1 to `ACROSS` / 2.
pub(crate) fn window(middle: Key) -> impl Iterator<Item = (Key, i32)> {
    let half = ACROSS / 2;
    let ring = |d: i32| if d < 0 { -d } else { d + 1 };
    (-half..half).flat_map(move |z| {
        (-half..half).map(move |x| (middle + IVec2::new(x, z), ring(x).max(ring(z))))
    })
}

impl Core {
    /// `sight` metres around the eye are covered, by samples `cell` metres apart near it.
    pub fn new(cell: f32, sight: f32, height: Box<Height>, plants: Vec<Plant>) -> Self {
        let cell = cell.max(0.05);
        let top = (sight / (SEEN * cell)).log2().ceil().max(0.0) as u32;
        let levels = (top + 1).min(MOST_LEVELS);
        let slots = levels as usize * SLOTS;
        let state = State {
            held: std::iter::repeat_with(|| None).take(slots).collect(),
            busy: vec![None; slots],
            ..Default::default()
        };
        Self {
            cell,
            sight: sight.min(SEEN * cell * (1u32 << (levels - 1)) as f32),
            levels,
            height,
            plants,
            clearing: OnceLock::new(),
            state: Mutex::new(state),
            wake: Condvar::new(),
            complete: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Where `clearing` says so, no plants are sown. Said once, before any are.
    pub fn clear(&self, clearing: Box<Clearing>) {
        let _ = self.clearing.set(clearing);
    }

    pub fn cleared(&self, at: Vec2, form: Form) -> bool {
        self.clearing.get().is_some_and(|clear| clear(at, form))
    }

    pub fn sight(&self) -> f32 {
        self.sight
    }

    pub fn levels(&self) -> u32 {
        self.levels
    }

    /// Metres between two samples of `level`.
    pub fn size(&self, level: u32) -> f32 {
        self.cell * (1u32 << level) as f32
    }

    /// The middle of each level's window for the eye at `head`.
    pub fn middle(&self, head: Vec2, level: u32) -> Key {
        middle(head, self.size(level))
    }

    /// The land's own height, never other than a number.
    pub fn true_height(&self, at: Vec2) -> f32 {
        let h = (self.height)(at);
        if h.is_finite() { h } else { 0.0 }
    }

    pub fn complete(&self) -> bool {
        self.complete.load(Ordering::Acquire)
    }

    pub fn say_complete(&self, complete: bool) {
        self.complete.store(complete, Ordering::Release);
    }

    pub fn origin(&self) -> IVec2 {
        self.lock().origin
    }

    /// Taken down to whole samples of the coarsest level: every level's samples then stay
    /// where they are.
    pub fn shift(&self, origin: IVec2) {
        let step = (self.size(self.levels - 1) as i32).max(1);
        self.lock().origin = origin.div_euclid(IVec2::splat(step)) * step;
    }

    /// The eye is at `head`: its surroundings are computed from now on.
    pub fn follow(&self, head: Vec2) {
        let mut state = self.lock();
        if !head.is_finite() || state.head == Some(head) {
            return;
        }
        state.head = Some(head);
        drop(state);
        self.wake.notify_all();
    }

    /// The land's function says otherwise from `low` to `high` than it did.
    pub fn changed(&self, low: Vec2, high: Vec2) {
        let mut state = self.lock();
        state.changes.push([low, high]);
        for (i, held) in state.held.iter_mut().enumerate() {
            let Some(held) = held else { continue };
            let size = self.size((i / SLOTS) as u32);
            if touches(held.key, size, [low, high]) {
                held.stale = true;
            }
        }
        drop(state);
        self.wake.notify_all();
    }

    /// The rectangles changed since the first `seen`, and how many there are now.
    pub fn changes_since(&self, seen: usize) -> (Vec<[Vec2; 2]>, usize) {
        let state = self.lock();
        let all = state.changes.len();
        (state.changes[seen.min(all)..].to_vec(), all)
    }

    /// Does `errand` on a worker, before the maps far off.
    pub fn errand(&self, errand: Errand) {
        self.lock().errands.push_back(errand);
        self.wake.notify_one();
    }

    /// For each of `wanted` (level, key) the chunk computed for it, if it is there.
    pub fn chunks(&self, wanted: &[(u32, Key)]) -> Vec<Option<Arc<Chunk>>> {
        let state = self.lock();
        wanted
            .iter()
            .map(|&(level, key)| {
                let held = state.held[level as usize * SLOTS + slot(key)].as_ref();
                held.filter(|h| h.key == key).map(|h| h.chunk.clone())
            })
            .collect()
    }

    /// Whether every window around the eye is computed as the land stands.
    pub fn settled(&self) -> bool {
        let mut state = self.lock();
        self.next_map(&mut state, i32::MAX).is_none() && state.busy.iter().all(Option::is_none)
    }

    /// The height at `at` as the finest level present has it; where none has, as the
    /// finest level will.
    pub fn height(&self, at: Vec2) -> f32 {
        let state = self.lock();
        for level in 0..self.levels {
            let p = at / self.size(level);
            let i = p.floor().as_ivec2();
            let key = i.div_euclid(IVec2::splat(CHUNK));
            let held = state.held[level as usize * SLOTS + slot(key)].as_ref();
            let Some(held) = held.filter(|h| h.key == key) else {
                continue;
            };
            let local = i - key * CHUNK;
            let h = |dx: i32, dz: i32| {
                held.chunk.heights[(local.y + dz) as usize * EDGE + (local.x + dx) as usize]
            };
            return between(p - i.as_vec2(), h);
        }
        drop(state);

        let p = at / self.cell;
        let i = p.floor();
        let h =
            |dx: i32, dz: i32| self.true_height((i + Vec2::new(dx as f32, dz as f32)) * self.cell);
        between(p - i, h)
    }

    /// The map most needed, among those at most `tier`: 0 the ground near the eye and the
    /// whole of the coarsest level, 1 the rest. Coarse before fine, near before far: a
    /// jump then shows soon, roughly.
    fn next_map(&self, state: &mut State, tier: i32) -> Option<(u32, Key)> {
        let head = state.head?;
        let mut best: Option<((i32, u32, i32), u32, Key)> = None;
        for level in (0..self.levels).rev() {
            let coarse = self.levels - 1 - level;
            for (key, ring) in window(self.middle(head, level)) {
                let i = level as usize * SLOTS + slot(key);
                let there = state.held[i]
                    .as_ref()
                    .is_some_and(|h| h.key == key && !h.stale);
                if there || state.busy[i].is_some() {
                    continue;
                }
                let far = i32::from(ring > NEAR_RING && coarse > 0);
                let order = (far, coarse, ring);
                if far <= tier && best.is_none_or(|(b, ..)| order < b) {
                    best = Some((order, level, key));
                }
            }
            if best.is_some_and(|((far, ..), ..)| far == 0) {
                break;
            }
        }
        best.map(|(_, level, key)| (level, key))
    }

    fn pick(&self, state: &mut State) -> Option<Job> {
        let seen = state.changes.len();
        let map = self.next_map(state, 0).or_else(|| {
            let idle = state.errands.is_empty();
            idle.then(|| self.next_map(state, 1)).flatten()
        });
        if let Some((level, key)) = map {
            state.busy[level as usize * SLOTS + slot(key)] = Some(key);
            return Some(Job::Map { level, key, seen });
        }
        state.errands.pop_front().map(Job::Errand)
    }

    fn run(&self, job: Job) {
        let (level, key, seen) = match job {
            Job::Errand(errand) => return errand(self),
            Job::Map { level, key, seen } => (level, key, seen),
        };
        let chunk = Arc::new(self.compute(level, key));
        let mut state = self.lock();
        let i = level as usize * SLOTS + slot(key);
        state.busy[i] = None;
        // Changed while it was computed: it serves, and is computed once more.
        let size = self.size(level);
        let stale = state.changes[seen..]
            .iter()
            .any(|&rect| touches(key, size, rect));
        state.held[i] = Some(Held { key, chunk, stale });
    }

    /// Does one job, if there is one: for tests, in place of the workers.
    #[cfg(test)]
    pub fn work(&self) -> bool {
        let job = self.pick(&mut self.lock());
        job.map(|job| self.run(job)).is_some()
    }

    fn compute(&self, level: u32, key: Key) -> Chunk {
        let size = self.size(level);
        let first = key * CHUNK;
        let wide = EDGE as i32 + 2 * STENCIL;
        let mut around = vec![0.0; (wide * wide) as usize];
        let inside = |d: i32| (0..EDGE as i32).contains(&d);
        for z in -STENCIL..EDGE as i32 + STENCIL {
            for x in -STENCIL..EDGE as i32 + STENCIL {
                // The corners of the margin are no neighbour of any sample.
                if !inside(x) && !inside(z) {
                    continue;
                }
                let at = (first + IVec2::new(x, z)).as_vec2() * size;
                around[((z + STENCIL) * wide + x + STENCIL) as usize] = self.true_height(at);
            }
        }
        let h = |x: i32, z: i32| around[((z + STENCIL) * wide + x + STENCIL) as usize];

        let mut heights = Vec::with_capacity(EDGE * EDGE);
        for z in 0..EDGE as i32 {
            heights.extend((0..EDGE as i32).map(|x| h(x, z)));
        }
        let mut lie = Vec::with_capacity((CHUNK * CHUNK) as usize * 4);
        for z in 0..CHUNK {
            for x in 0..CHUNK {
                let at = (first + IVec2::new(x, z)).as_vec2() * size;
                let near = |dx, dz| h(x + dx, z + dz);
                lie.extend(texel::texel(near, size, at, &self.plants));
            }
        }
        let half = CHUNK / 2;
        let bounds = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(qx, qz)| {
            let samples =
                (0..=half).flat_map(|z| (0..=half).map(move |x| h(qx * half + x, qz * half + z)));
            samples.fold([f32::MAX, f32::MIN], |[lo, hi], h| [lo.min(h), hi.max(h)])
        });
        Chunk {
            heights: heights.into(),
            lie: lie.into(),
            bounds,
        }
    }

    fn serve(&self) {
        let mut state = self.lock();
        while !state.closed {
            let Some(job) = self.pick(&mut state) else {
                state = self
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            drop(state);
            self.run(job);
            state = self.lock();
        }
    }

    fn close(&self) {
        self.lock().closed = true;
        self.wake.notify_all();
    }
}

/// Whether the samples of chunk `key` of `size` metres a sample, or those its stencil
/// reads, lie in `rect`.
fn touches(key: Key, size: f32, [low, high]: [Vec2; 2]) -> bool {
    let from = (key * CHUNK - IVec2::splat(STENCIL)).as_vec2() * size;
    let to = (key * CHUNK + IVec2::splat(CHUNK + STENCIL)).as_vec2() * size;
    from.cmple(high).all() && to.cmpge(low).all()
}

/// The height at `f` within a square of samples `h`: two triangles, cut from (0, 0) to
/// (1, 1), as the ground is drawn.
pub(crate) fn between(f: Vec2, h: impl Fn(i32, i32) -> f32) -> f32 {
    if f.x >= f.y {
        h(0, 0) + (h(1, 0) - h(0, 0)) * f.x + (h(1, 1) - h(1, 0)) * f.y
    } else {
        h(0, 0) + (h(1, 1) - h(0, 1)) * f.x + (h(0, 1) - h(0, 0)) * f.y
    }
}

/// The core and its workers, who end when the last land that holds it is gone.
pub(crate) struct Wander {
    pub core: Arc<Core>,
}

impl std::fmt::Debug for Wander {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.write_str("Wander")
    }
}

impl Wander {
    pub fn new(core: Core) -> Self {
        let core = Arc::new(core);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        for _ in 0..(cores / 4).clamp(1, MOST_WORKERS) {
            let core = core.clone();
            let spawned = std::thread::Builder::new()
                .name("klang-land".into())
                .spawn(move || core.serve());
            if let Err(why) = spawned {
                log::error!("stage: no thread for the land: {why}");
            }
        }
        Self { core }
    }
}

impl Drop for Wander {
    fn drop(&mut self) {
        self.core.close();
    }
}

#[cfg(test)]
#[path = "wander_test.rs"]
mod tests;
