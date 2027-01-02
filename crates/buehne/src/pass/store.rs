//! The numbers and textures every pass reads: bind group 0 of `kernel.wgsl`.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

use super::album::Album;
use crate::grain::{self, Grain};
use crate::light::Lamp;
use crate::quality::Quality;
use crate::scene::{OWN, Setting};
use crate::sound::{BANDS, Sound, TRACE};
use crate::view::View;

/// As in the shader.
pub const LAMPS: usize = 24;
pub const SPOTS: usize = 4;
/// Eyes that can be drawn at once.
pub const EYES: usize = 2;
/// Looks along a slant that the card may take at a tiled map.
const SLANTED: u16 = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawLamp {
    at: Vec3,
    reach: f32,
    colour: Vec3,
    spread: f32,
    way: Vec3,
    halo: f32,
    /// Its shadow map, from 1 (0: none), and how much of that shadow there is.
    map: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    see: Mat4,
    back: Mat4,
    sunmap: Mat4,
    farmap: Mat4,
    spotmap: [Mat4; SPOTS],
    at: Vec3,
    time: f32,
    sun: Vec3,
    beams: f32,
    sunlight: Vec3,
    sunreach: f32,
    skylight: Vec3,
    lamps: u32,
    ground: Vec3,
    airsteps: u32,
    fog: Vec3,
    density: f32,
    size: Vec4,
    sound: Vec4,
    beat: Vec4,
    more: Vec4,
    hits: Vec4,
    course: Vec4,
    mood: Vec4,
    /// `Setting::dry`.
    dry: u32,
    /// `Scene::far_shade`.
    farreach: f32,
    pad: [u32; 2],
    bands: [f32; BANDS],
    own: [Vec4; OWN],
}

/// What a view's numbers are for. The shaders read it in `frame.mood.w`.
#[derive(Clone, Copy)]
pub enum Look {
    /// The picture of an eye.
    Straight,
    /// A picture that water mirrors (`water.rs`).
    Mirrored,
}

/// What a frame is drawn with, apart from the view.
pub struct Moment<'a> {
    pub setting: &'a Setting,
    pub sound: &'a Sound,
    pub quality: &'a Quality,
    pub time: f32,
    pub sunmap: Mat4,
    /// The far map and its radius.
    pub far: Option<(Mat4, f32)>,
    /// Lamps chosen for this frame, those with a shadow first; one map each.
    pub lamps: &'a [Lamp],
    pub spotmaps: &'a [Mat4],
    /// The strength of each of these maps' shadows, 0..1.
    pub shades: &'a [f32],
}

pub struct Store {
    pub layout: wgpu::BindGroupLayout,
    pub groups: Vec<wgpu::BindGroup>,
    frames: Vec<wgpu::Buffer>,
    lamps: wgpu::Buffer,
    trace: wgpu::Texture,
    smooth: wgpu::Sampler,
    grains: wgpu::TextureView,
    tiled: wgpu::Sampler,
    pub album: Album,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        // Compute: the steps of swarms (`flock.rs`).
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    }
}

/// The layout entry of a buffer the shader calls `uniform`.
pub fn uniform(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

pub fn texture(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
    )
}

pub fn sampler(binding: u32, kind: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Sampler(kind))
}

pub const SMOOTH: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };

pub fn buffer(device: &wgpu::Device, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("stage numbers"),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn upload(
    device: &wgpu::Device,
    size: [u32; 3],
    levels: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("stage data"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Store {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, grains: &[Grain]) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage"),
            entries: &[
                uniform(0),
                uniform(1),
                sampler(2, wgpu::SamplerBindingType::Filtering),
                texture(3, SMOOTH, wgpu::TextureViewDimension::D2),
                texture(4, SMOOTH, wgpu::TextureViewDimension::D2Array),
                texture(5, SMOOTH, wgpu::TextureViewDimension::D2Array),
                texture(6, SMOOTH, wgpu::TextureViewDimension::D2Array),
                uniform(7),
                sampler(8, wgpu::SamplerBindingType::Filtering),
                texture(9, SMOOTH, wgpu::TextureViewDimension::D2Array),
                sampler(10, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let lamps = buffer(device, size_of::<[RawLamp; LAMPS]>());
        let trace = upload(
            device,
            [BANDS as u32, TRACE as u32, 1],
            1,
            wgpu::TextureFormat::R8Unorm,
        );
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let tiled = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: SLANTED,
            ..Default::default()
        });
        let frames: Vec<_> = (0..EYES).map(|_| Self::numbers(device)).collect();
        let mut store = Self {
            layout,
            groups: Vec::new(),
            frames,
            lamps,
            trace,
            smooth,
            grains: layered(device, queue, &Baked::new(grains)),
            tiled,
            album: Album::new(device),
        };
        store.bind(device);
        store
    }

    /// Takes the maps of another scene and hands back those it had.
    pub fn swap_grains(&mut self, device: &wgpu::Device, other: &mut wgpu::TextureView) {
        std::mem::swap(&mut self.grains, other);
        self.bind(device);
    }

    /// Makes the groups anew: the pictures' textures may be others.
    fn bind(&mut self, device: &wgpu::Device) {
        self.groups = self
            .frames
            .iter()
            .map(|frame| self.bound(device, frame))
            .collect();
    }

    /// Group 0 with the numbers of `frame`.
    pub fn bound(&self, device: &wgpu::Device, frame: &wgpu::Buffer) -> wgpu::BindGroup {
        let trace = super::whole(&self.trace);
        let [small, fine, ink, table, sharp] = self.album.bindings();
        let parts = [
            frame.as_entire_binding(),
            self.lamps.as_entire_binding(),
            wgpu::BindingResource::Sampler(&self.smooth),
            wgpu::BindingResource::TextureView(&trace),
            small,
            fine,
            ink,
            table,
            sharp,
            wgpu::BindingResource::TextureView(&self.grains),
            wgpu::BindingResource::Sampler(&self.tiled),
        ];
        group(device, &self.layout, parts)
    }

    /// A buffer for the numbers of one view.
    pub fn numbers(device: &wgpu::Device) -> wgpu::Buffer {
        buffer(device, size_of::<Frame>())
    }

    /// One frame's share of the pictures to the card (`Album::sync`).
    pub fn pictures(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        count: u32,
        close: &[u32],
    ) {
        if self.album.sync(device, queue, count, close) {
            self.bind(device);
        }
    }

    /// Writes what `eye` sees by, `size` pixels large.
    pub fn eye(&self, queue: &wgpu::Queue, eye: usize, view: &View, size: Vec2, now: &Moment) {
        let see = view.matrix();
        let seen = (Look::Straight, [see, see.inverse()], view.at);
        Self::write(queue, &self.frames[eye], seen, size, now);
    }

    /// Writes anew where `eye` sees from, over what `eye()` wrote: nothing else changes.
    pub fn turn(&self, queue: &wgpu::Queue, eye: usize, view: &View) {
        let see = view.matrix();
        Self::moved(queue, &self.frames[eye], [see, see.inverse()], view.at);
    }

    /// Writes where a view's numbers in `to` see from.
    pub fn moved(queue: &wgpu::Queue, to: &wgpu::Buffer, see_back: [Mat4; 2], at: Vec3) {
        const SEE: u64 = std::mem::offset_of!(Frame, see) as u64;
        const AT: u64 = std::mem::offset_of!(Frame, at) as u64;
        queue.write_buffer(to, SEE, bytemuck::cast_slice(&see_back));
        queue.write_buffer(to, AT, bytemuck::bytes_of(&at));
    }

    /// Writes into `to` the numbers of a view from `at`: `see` into the picture, `back` out
    /// of it, `size` pixels large.
    pub fn write(
        queue: &wgpu::Queue,
        to: &wgpu::Buffer,
        (look, [see, back], at): (Look, [Mat4; 2], Vec3),
        size: Vec2,
        now: &Moment,
    ) {
        let (set, sound) = (now.setting, now.sound);
        let mut spotmap = [Mat4::IDENTITY; SPOTS];
        for (to, from) in spotmap.iter_mut().zip(now.spotmaps) {
            *to = *from;
        }
        let mood = sound.mood;
        let newest = (sound.head as f32 + 0.5) / TRACE as f32;
        let frame = Frame {
            see,
            back,
            sunmap: now.sunmap,
            farmap: now.far.map_or(Mat4::ZERO, |far| far.0),
            spotmap,
            at,
            time: now.time,
            sun: set.sun.way.normalize_or(Vec3::Y),
            beams: set.sun.beams,
            sunlight: set.sun.colour,
            sunreach: set.sun.radius,
            skylight: set.sky,
            lamps: now.lamps.len() as u32,
            ground: set.ground,
            airsteps: now.quality.air,
            fog: set.air.haze.colour,
            density: set.air.haze.density,
            size: Vec4::new(size.x, size.y, 1.0 / size.x, 1.0 / size.y),
            sound: Vec4::new(sound.low, sound.mid, sound.high, sound.level),
            beat: Vec4::new(sound.beat, sound.phase, sound.count, sound.swell),
            more: Vec4::new(set.air.haze.height, set.exposure, set.bloom, newest),
            hits: Vec3::from_array(sound.onset).extend(sound.drop),
            course: Vec4::new(sound.calm, sound.build, sound.bright, sound.rough),
            mood: Vec4::new(mood.energy, mood.valence, mood.tempo, look as u32 as f32),
            dry: now.setting.dry,
            farreach: now.far.map_or(0.0, |far| far.1),
            pad: [0; 2],
            bands: sound.bands,
            own: set.own,
        };
        queue.write_buffer(to, 0, bytemuck::bytes_of(&frame));
    }

    /// Writes what both eyes share.
    pub fn shared(&self, queue: &wgpu::Queue, now: &Moment) {
        let mut raw = [RawLamp::zeroed(); LAMPS];
        for (i, (to, lamp)) in raw.iter_mut().zip(now.lamps).enumerate() {
            let shade = now.shades.get(i);
            let map = shade.map_or(Vec4::ZERO, |&s| Vec4::new(i as f32 + 1.0, s, 0.0, 0.0));
            *to = RawLamp {
                at: lamp.at,
                reach: lamp.reach.max(0.01),
                colour: lamp.colour,
                spread: lamp.spread,
                way: lamp.way,
                halo: lamp.halo,
                map,
            };
        }
        queue.write_buffer(&self.lamps, 0, bytemuck::cast_slice(&raw));

        let rows: Vec<u8> = now
            .sound
            .trace
            .iter()
            .flatten()
            .map(|v| (v * 255.0) as u8)
            .collect();
        copy(
            queue,
            &self.trace,
            [0, 0],
            [BANDS as u32, TRACE as u32],
            1,
            &rows,
        );
    }
}

/// A scene's grains worked out, not yet on the card: for any thread.
pub struct Baked(Vec<Vec<Vec<u8>>>);

impl Baked {
    pub fn new(grains: &[Grain]) -> Self {
        Self(grains.iter().map(grain::baked).collect())
    }
}

/// The maps of `grains`, a layer each; one texel where there are none.
pub fn layered(device: &wgpu::Device, queue: &wgpu::Queue, grains: &Baked) -> wgpu::TextureView {
    let (side, levels) = if grains.0.is_empty() {
        (1, 1)
    } else {
        (grain::SIDE, grain::LEVELS)
    };
    let size = [side, side, grains.0.len().max(1) as u32];
    let texture = upload(device, size, levels, wgpu::TextureFormat::Rgba8Unorm);
    for (layer, grain) in (0..).zip(&grains.0) {
        for (level, bytes) in (0..).zip(grain) {
            let side = side >> level;
            copy(queue, &texture, [level, layer], [side, side], 4, bytes);
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// `place`: level and layer.
fn copy(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    place: [u32; 2],
    size: [u32; 2],
    pixel: u32,
    bytes: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: place[0],
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: place[1],
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * pixel),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
}

/// A bind group of `parts`, bound in their order.
pub fn group<const N: usize>(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    parts: [wgpu::BindingResource; N],
) -> wgpu::BindGroup {
    let entries: Vec<_> = parts
        .into_iter()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("stage"),
        layout,
        entries: &entries,
    })
}
