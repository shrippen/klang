//! The pictures on the card: an array of textures for each kind of copy, and a table that
//! says where each id lies. Only so much goes there in one frame.
//!
//! ```text
//!  add ──► places (which layer) ──► queue ──sync, `UPLOAD` bytes a frame──► layers, then table
//!
//!  table[id] = (small + 1 | -(ink + 1) | 0: missing,  fine + 1 | 0,  share right, down)
//! ```

use std::collections::VecDeque;

use glam::Vec4;

use super::places::{Held, Moved, Places, Sort};
use super::store::buffer;
use crate::picture::{FINE, FINE_LEVELS, IDS, INK, Level, Picture, Prepared, Refused, SMALL};

/// Bytes that go to the card in one frame at most; one picture at least.
const UPLOAD: usize = 8 << 20;
/// Colour pictures and words held at once, if the card has that many layers. They are the
/// same at every quality: none is lost by changing it.
const COVERS: u32 = 1024;
const TITLES: u32 = 128;
/// Layers a texture begins with; it doubles as needed.
const FIRST: [u32; 3] = [16, 4, 4];

/// The textures, as they are numbered.
const SMALLS: usize = 0;
const FINES: usize = 1;
const INKS: usize = 2;

/// An array of textures of one shape.
struct Stack {
    size: [u32; 2],
    levels: u32,
    format: wgpu::TextureFormat,
    /// Bytes a pixel.
    pixel: u32,
    /// Layers for pictures; 0 while there is only a stand-in of one pixel.
    layers: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

fn array(
    device: &wgpu::Device,
    size: [u32; 2],
    layers: u32,
    levels: u32,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pictures"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: layers,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    (texture, view)
}

fn extent(size: [u32; 2], layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: layers,
    }
}

fn place(texture: &wgpu::Texture, level: u32, layer: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: level,
        origin: wgpu::Origin3d {
            x: 0,
            y: 0,
            z: layer,
        },
        aspect: wgpu::TextureAspect::All,
    }
}

impl Stack {
    fn new(
        device: &wgpu::Device,
        size: [u32; 2],
        levels: u32,
        format: wgpu::TextureFormat,
        pixel: u32,
    ) -> Self {
        let (texture, view) = array(device, [1, 1], 1, 1, format);
        Self {
            size,
            levels,
            format,
            pixel,
            layers: 0,
            texture,
            view,
        }
    }

    /// Another texture of `layers`; `keep` (from, to) goes over into it. Sent at once, so it
    /// is done before anything written afterwards.
    fn remake(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: u32,
        keep: &[(u32, u32)],
    ) {
        let (size, levels) = match layers {
            0 => ([1, 1], 1),
            _ => (self.size, self.levels),
        };
        let (texture, view) = array(device, size, layers.max(1), levels, self.format);
        let mut orders = device.create_command_encoder(&Default::default());
        for &(from, to) in keep {
            for level in 0..self.levels {
                let size = self.size.map(|n| (n >> level).max(1));
                orders.copy_texture_to_texture(
                    place(&self.texture, level, from),
                    place(&texture, level, to),
                    extent(size, 1),
                );
            }
        }
        queue.submit([orders.finish()]);
        (self.texture, self.view, self.layers) = (texture, view, layers);
    }

    /// Makes room for `need` layers, `first` to begin with, `most` at most. True when the
    /// texture is another one now.
    fn grow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        need: u32,
        [first, most]: [u32; 2],
    ) -> bool {
        if need <= self.layers {
            return false;
        }
        let layers = need.next_power_of_two().max(first).min(most);
        let keep: Vec<_> = (0..self.layers).map(|at| (at, at)).collect();
        self.remake(device, queue, layers, &keep);
        true
    }

    fn write(&self, queue: &wgpu::Queue, layer: u32, levels: &[Level]) {
        for (level, data) in (0..).zip(levels) {
            queue.write_texture(
                place(&self.texture, level, layer),
                &data.bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(data.size[0] * self.pixel),
                    rows_per_image: None,
                },
                extent(data.size, 1),
            );
        }
    }

    fn bytes(&self) -> u64 {
        let layer: u64 = (0..self.levels)
            .map(|level| {
                let [w, h] = self.size.map(|n| u64::from((n >> level).max(1)));
                w * h * u64::from(self.pixel)
            })
            .sum();
        layer * u64::from(self.layers)
    }
}

pub struct Album {
    places: Places,
    stacks: [Stack; 3],
    pending: VecDeque<(u32, Picture)>,
    table: Vec<Vec4>,
    /// The table differs from the card's copy.
    stale: bool,
    buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// Fine copies kept at once, as of late.
    count: u32,
}

impl Album {
    pub fn new(device: &wgpu::Device) -> Self {
        let layers = device.limits().max_texture_array_layers;
        let colour = wgpu::TextureFormat::Rgba8UnormSrgb;
        let stacks = [
            Stack::new(device, [SMALL; 2], SMALL.ilog2() + 1, colour, 4),
            Stack::new(device, [FINE; 2], FINE_LEVELS, colour, 4),
            Stack::new(
                device,
                INK,
                INK[0].ilog2() + 1,
                wgpu::TextureFormat::Rg8Unorm,
                2,
            ),
        ];
        // Sharp at a slant where the card can; wgpu leaves it out where it cannot.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        Self {
            places: Places::new(COVERS.min(layers), TITLES.min(layers)),
            stacks,
            pending: VecDeque::new(),
            table: vec![Vec4::ZERO; IDS as usize],
            stale: false,
            buffer: buffer(device, size_of::<Vec4>() * IDS as usize),
            sampler,
            count: 0,
        }
    }

    /// What the shaders bind: small, fine, ink, table, sampler.
    pub fn bindings(&self) -> [wgpu::BindingResource<'_>; 5] {
        let [small, fine, ink] = &self.stacks;
        [
            wgpu::BindingResource::TextureView(&small.view),
            wgpu::BindingResource::TextureView(&fine.view),
            wgpu::BindingResource::TextureView(&ink.view),
            self.buffer.as_entire_binding(),
            wgpu::BindingResource::Sampler(&self.sampler),
        ]
    }

    /// Takes a picture in, to go to the card with one of the next frames. One already there
    /// under `id` is shown until then. `count`: fine copies kept at once.
    pub fn add(&mut self, id: u32, mut picture: Picture, count: u32) -> Result<(), Refused> {
        let sort = match picture.data {
            Prepared::Colour { .. } => Sort::Colour,
            Prepared::Ink { .. } => Sort::Ink,
        };
        let before = self.places.held(id);
        let (held, gone) = self.places.admit(id, sort, count)?;
        // Of another sort: what was shown lies in layers that are free now.
        if before.is_some_and(|b| std::mem::discriminant(&b) != std::mem::discriminant(&held)) {
            self.show(id, Vec4::ZERO);
        }
        if let Some(gone) = gone {
            self.blunt(gone);
        }
        if !matches!(held, Held::Colour { fine: Some(_), .. }) {
            picture.data.coarsen();
        }
        self.pending.retain(|(other, _)| *other != id);
        self.pending.push_back((id, picture));
        Ok(())
    }

    pub fn forget(&mut self, id: u32) {
        if self.places.held(id).is_none() {
            return;
        }
        self.places.forget(id);
        self.pending.retain(|(other, _)| *other != id);
        self.show(id, Vec4::ZERO);
    }

    pub fn forget_letters(&mut self) {
        for id in self.places.letters() {
            self.forget(id);
        }
    }

    pub fn wanted(&self) -> Vec<u32> {
        self.places.wanted(self.count)
    }

    pub fn queued(&self) -> usize {
        self.pending.len()
    }

    /// What the textures take of the card.
    pub fn bytes(&self) -> u64 {
        self.stacks.iter().map(Stack::bytes).sum()
    }

    fn show(&mut self, id: u32, entry: Vec4) {
        self.table[id as usize] = entry;
        self.stale = true;
    }

    /// `id` lost its fine layer.
    fn blunt(&mut self, id: u32) {
        let mut entry = self.table[id as usize];
        entry.y = 0.0;
        self.show(id, entry);
        for (other, picture) in &mut self.pending {
            if *other == id {
                picture.data.coarsen();
            }
        }
    }

    /// One frame's work: the fine copies as many as `count`, the close ones noted, and some
    /// of what waits written. True when the bindings changed.
    pub fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        count: u32,
        close: &[u32],
    ) -> bool {
        self.count = count.min(device.limits().max_texture_array_layers);
        self.places.see(close);
        let mut changed = self.shrink(device, queue);
        changed |= self.grow(device, queue);
        self.upload(queue);
        if self.stale {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.table));
            self.stale = false;
        }
        changed
    }

    /// A plainer quality keeps fewer fine copies.
    fn shrink(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let moved = self.places.shrink(self.count);
        let had = self.stacks[FINES].layers;
        if moved.is_empty() && had <= self.count {
            return false;
        }
        for &Moved { id, to, .. } in &moved {
            match to {
                Some(to) if self.table[id as usize].y > 0.0 => {
                    self.table[id as usize].y = to as f32 + 1.0;
                    self.stale = true;
                }
                Some(_) => {}
                None => self.blunt(id),
            }
        }
        let layers = had.min(self.count);
        // Layers only reserved so far have nothing to take along.
        let keep: Vec<_> = moved
            .iter()
            .filter_map(|m| Some((m.from, m.to?)))
            .filter(|&(from, to)| from < had && to < layers)
            .collect();
        self.stacks[FINES].remake(device, queue, layers, &keep);
        true
    }

    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let layers = device.limits().max_texture_array_layers;
        let needs = [
            (self.places.small().high(), COVERS.min(layers)),
            (self.places.fine_high(), self.count),
            (self.places.ink().high(), TITLES.min(layers)),
        ];
        let mut changed = false;
        for ((stack, (need, most)), first) in self.stacks.iter_mut().zip(needs).zip(FIRST) {
            changed |= stack.grow(device, queue, need, [first, most]);
        }
        changed
    }

    fn upload(&mut self, queue: &wgpu::Queue) {
        let mut spent = 0;
        while let Some((_, picture)) = self.pending.front() {
            spent += picture.data.bytes();
            if spent > UPLOAD && spent > picture.data.bytes() {
                return;
            }
            let Some((id, picture)) = self.pending.pop_front() else {
                return;
            };
            self.write(queue, id, &picture);
        }
    }

    fn write(&mut self, queue: &wgpu::Queue, id: u32, picture: &Picture) {
        let [right, down] = picture.share;
        let entry = match (self.places.held(id), &picture.data) {
            (Some(Held::Colour { small, fine }), Prepared::Colour { small: s, fine: f }) => {
                self.stacks[SMALLS].write(queue, small, s);
                let fine = fine.filter(|_| !f.is_empty());
                if let Some(layer) = fine {
                    self.stacks[FINES].write(queue, layer, f);
                }
                let fine = fine.map_or(0.0, |at| at as f32 + 1.0);
                Vec4::new(small as f32 + 1.0, fine, right, down)
            }
            (Some(Held::Ink { layer }), Prepared::Ink { levels }) => {
                self.stacks[INKS].write(queue, layer, levels);
                Vec4::new(-(layer as f32) - 1.0, 0.0, right, down)
            }
            _ => return,
        };
        self.show(id, entry);
    }
}
