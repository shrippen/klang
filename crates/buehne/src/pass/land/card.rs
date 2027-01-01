//! A roaming land on the card (`shaders/land_wander.wgsl`): a few chunks a frame go from
//! the processor's maps into the layers, and only what lies there whole is drawn.
//!
//! ```text
//!  wander::Core ──chunks──► layers ──ring──► the finest level drawn (`base`)
//!   (its threads)  ≤ UPLOADS    └──► nodes, each only once its chunks are there
//! ```
//! A level that lags (a jump, the start) is left out with all finer ones: the coarser level
//! draws its ground, with no crack between them.

use std::sync::Arc;

use glam::{IVec2, Vec2, Vec3};

use super::roam::{RANGE, away};
use crate::land::NODE;
use crate::land::wander::{
    ACROSS, CHUNK, Chunk, Core, EDGE, Key, MOST_LEVELS, NEAR_RING, SLOTS, WIDE, slot, window,
};
use crate::pass::store;

/// Chunks taken to the card in one frame: 384 KB.
const UPLOADS: usize = 48;
/// Samples a node spans, and with it the sample where the next one begins.
const SPAN: i32 = NODE as i32;

pub struct Card {
    core: Arc<Core>,
    /// Heights and how the land lies, a layer for each level.
    pub maps: [wgpu::Texture; 2],
    /// `held_` in the shader.
    pub rects: wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    /// `SLOTS` for each level: what lies on the card.
    held: Vec<Option<(Key, Arc<Chunk>)>>,
    /// For each level the ring around its window's middle up to which all is there.
    rings: Vec<i32>,
    /// Whether every window is there as the land stands.
    whole: bool,
}

fn layers(device: &wgpu::Device, levels: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("land"),
        size: wgpu::Extent3d {
            width: WIDE,
            height: WIDE,
            depth_or_array_layers: levels,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

/// Writes the `CHUNK`² texels of slot `slot` into layer `level`.
fn write(queue: &wgpu::Queue, (slot, level): (usize, u32), map: &wgpu::Texture, bytes: &[u8]) {
    let across = ACROSS as usize;
    let side = CHUNK as u32;
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: map,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: (slot % across) as u32 * side,
                y: (slot / across) as u32 * side,
                z: level,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side * 4),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
    );
}

impl Card {
    pub fn new(device: &wgpu::Device, core: Arc<Core>) -> Self {
        let levels = core.levels();
        let slots = levels as usize * SLOTS;
        Self {
            maps: [
                layers(device, levels, wgpu::TextureFormat::R32Float),
                layers(device, levels, wgpu::TextureFormat::Rgba8Unorm),
            ],
            rects: store::buffer(device, MOST_LEVELS as usize * size_of::<[f32; 4]>()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("land"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            held: std::iter::repeat_with(|| None).take(slots).collect(),
            rings: vec![0; levels as usize],
            whole: false,
            core,
        }
    }

    pub fn core(&self) -> &Arc<Core> {
        &self.core
    }

    pub fn whole(&self) -> bool {
        self.whole
    }

    pub fn top(&self) -> u32 {
        self.core.levels() - 1
    }

    fn at(&self, level: u32, key: Key) -> Option<&Arc<Chunk>> {
        let held = self.held[level as usize * SLOTS + slot(key)].as_ref();
        held.filter(|(k, _)| *k == key).map(|(_, chunk)| chunk)
    }

    /// Takes the chunks newly computed around `head` (in the world) to the card, coarse
    /// and near first, and says what is held.
    pub fn take(&mut self, queue: &wgpu::Queue, head: Vec2) {
        self.core.follow(head);
        // Asked before the chunks are read: what is settled now is among them.
        let settled = self.core.settled();
        let wanted: Vec<(u32, Key, i32)> = (0..=self.top())
            .rev()
            .flat_map(|level| {
                let around = window(self.core.middle(head, level));
                around.map(move |(key, ring)| (level, key, ring))
            })
            .collect();
        let keys: Vec<_> = wanted.iter().map(|&(level, key, _)| (level, key)).collect();
        let chunks = self.core.chunks(&keys);

        let mut news: Vec<_> = wanted
            .iter()
            .zip(chunks)
            .filter_map(|(&(level, key, ring), chunk)| {
                let chunk = chunk?;
                let old = self.at(level, key);
                let new = old.is_none_or(|old| !Arc::ptr_eq(old, &chunk));
                new.then_some((level, key, ring, chunk))
            })
            .collect();
        news.sort_by_key(|&(level, _, ring, _)| (ring > NEAR_RING, self.top() - level, ring));
        let all = settled && news.len() <= UPLOADS;
        for (level, key, _, chunk) in news.into_iter().take(UPLOADS) {
            self.put(queue, level, key, chunk);
        }

        self.measure(queue, head);
        self.whole &= all;
    }

    fn put(&mut self, queue: &wgpu::Queue, level: u32, key: Key, chunk: Arc<Chunk>) {
        let heights: Vec<f32> = chunk
            .heights
            .as_chunks::<EDGE>()
            .0
            .iter()
            .take(CHUNK as usize)
            .flat_map(|row| row[..CHUNK as usize].iter().copied())
            .collect();
        let at = (slot(key), level);
        write(queue, at, &self.maps[0], bytemuck::cast_slice(&heights));
        write(queue, at, &self.maps[1], &chunk.lie);
        self.held[level as usize * SLOTS + slot(key)] = Some((key, chunk));
    }

    /// The rings each level holds whole, and the squares they make, for the shader.
    fn measure(&mut self, queue: &wgpu::Queue, head: Vec2) {
        let mut rects = [[1.0f32, 1.0, -1.0, -1.0]; MOST_LEVELS as usize];
        let mut whole = true;
        for level in 0..=self.top() {
            let middle = self.core.middle(head, level);
            let half = ACROSS / 2;
            let missing = window(middle).filter(|&(key, _)| self.at(level, key).is_none());
            let ring = missing.map(|(_, ring)| ring - 1).min().unwrap_or(half);
            self.rings[level as usize] = ring;
            whole &= ring == half;
            if ring > 0 {
                // A sample in from the edge: a blend reads one further.
                let size = self.core.size(level);
                let low = ((middle - ring) * CHUNK + 1).as_vec2() * size;
                let high = ((middle + ring) * CHUNK - 1).as_vec2() * size;
                let origin = self.core.origin().as_vec2();
                let (low, high) = (low - origin, high - origin);
                rects[level as usize] = [low.x, low.y, high.x, high.y];
            }
        }
        self.whole = whole;
        queue.write_buffer(&self.rects, 0, bytemuck::cast_slice(&rects));
    }

    /// The finest level drawn: at least `least`, and none that does not hold the ground
    /// drawn from it, nor a finer one than such.
    pub fn base(&self, least: u32) -> u32 {
        let top = self.top();
        let lags = (0..top).rev().find(|&l| self.rings[l as usize] < NEAR_RING);
        lags.map_or(0, |l| l + 1).max(least).min(top)
    }

    /// The lowest and highest ground of node `node` of `level`, if all it is drawn from
    /// is on the card.
    fn bounds(&self, level: u32, node: IVec2) -> Option<[f32; 2]> {
        let first = node * SPAN;
        let from = first.div_euclid(IVec2::splat(CHUNK));
        let to = (first + SPAN).div_euclid(IVec2::splat(CHUNK));
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                self.at(level, IVec2::new(x, z))?;
            }
        }
        let chunk = self.at(level, node.div_euclid(IVec2::splat(2)))?;
        let quadrant = node.rem_euclid(IVec2::splat(2));
        let [lo, hi] = chunk.bounds[(quadrant.y * 2 + quadrant.x) as usize];
        // Between coarse samples the finer ground may stand a little beyond them.
        let room = if level > 0 {
            self.core.size(level)
        } else {
            0.0
        };
        Some([lo - room, hi + room])
    }

    /// The nodes within sight of `head` (in the world) that `wanted` asks for, none finer
    /// than `base`, as (first corner x, z, level, 0). `wanted` and the corners count from
    /// `origin`.
    pub fn nodes(
        &self,
        head: Vec2,
        base: u32,
        origin: Vec2,
        wanted: impl Fn(Vec3, Vec3) -> bool,
        out: &mut Vec<[f32; 4]>,
    ) {
        let top = self.top();
        let (size, sight) = (self.core.size(top) * SPAN as f32, self.core.sight());
        let from = ((head - sight) / size).floor().as_ivec2();
        let to = ((head + sight) / size).floor().as_ivec2();
        let walk = Walk {
            card: self,
            head,
            base,
            origin,
            wanted,
        };
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                let low = Vec2::new(x as f32, z as f32) * size;
                if away(head, low, low + size) < sight {
                    walk.node(top, IVec2::new(x, z), out);
                }
            }
        }
    }
}

struct Walk<'a, F: Fn(Vec3, Vec3) -> bool> {
    card: &'a Card,
    head: Vec2,
    base: u32,
    origin: Vec2,
    wanted: F,
}

impl<F: Fn(Vec3, Vec3) -> bool> Walk<'_, F> {
    /// As `roam::Walk::nodes`, on a land without edge.
    fn node(&self, level: u32, node: IVec2, out: &mut Vec<[f32; 4]>) {
        let size = self.card.core.size(level) * SPAN as f32;
        let low = node.as_vec2() * size;
        let Some([lo, hi]) = self.card.bounds(level, node) else {
            return;
        };
        let near = low - self.origin;
        let box_low = Vec3::new(near.x, lo, near.y);
        let box_high = Vec3::new(near.x + size, hi, near.y + size);
        if !(self.wanted)(box_low, box_high) {
            return;
        }
        let reach = RANGE * self.card.core.size(level) * SPAN as f32 * 0.5;
        if level > self.base && away(self.head, low, low + size) < reach {
            for child in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.node(level - 1, node * 2 + IVec2::from(child), out);
            }
            return;
        }
        out.push([near.x, near.y, level as f32, 0.0]);
    }
}
