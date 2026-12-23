//! The numbers and textures every pass reads: bind group 0 of `kernel.wgsl`.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::light::Lamp;
use crate::picture::{Picture, SIDE, SLOTS};
use crate::quality::Quality;
use crate::scene::{OWN, Setting};
use crate::sound::{BANDS, Sound, TRACE};
use crate::view::View;

/// As in the shader.
pub const LAMPS: usize = 24;
pub const SPOTS: usize = 4;
/// Eyes that can be drawn at once.
pub const EYES: usize = 2;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawLamp {
    at: Vec3,
    reach: f32,
    colour: Vec3,
    spread: f32,
    way: Vec3,
    halo: f32,
    /// Its shadow map, from 1; 0: none.
    map: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    see: Mat4,
    back: Mat4,
    sunmap: Mat4,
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
    bands: [f32; BANDS],
    shares: [Vec4; SLOTS as usize],
    own: [Vec4; OWN],
}

/// What a frame is drawn with, apart from the view.
pub struct Moment<'a> {
    pub setting: &'a Setting,
    pub sound: &'a Sound,
    pub quality: &'a Quality,
    pub time: f32,
    pub sunmap: Mat4,
    /// Lamps chosen for this frame, those with a shadow first; one map each.
    pub lamps: &'a [Lamp],
    pub spotmaps: &'a [Mat4],
}

pub struct Store {
    pub layout: wgpu::BindGroupLayout,
    pub groups: Vec<wgpu::BindGroup>,
    frames: Vec<wgpu::Buffer>,
    lamps: wgpu::Buffer,
    trace: wgpu::Texture,
    pictures: wgpu::Texture,
    shares: [Vec4; SLOTS as usize],
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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

/// Sizes a picture is kept in, each half the one before: far away it does not flicker.
const PICTURE_LEVELS: u32 = 6;

impl Store {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stage"),
            entries: &[
                uniform(0),
                uniform(1),
                sampler(2, wgpu::SamplerBindingType::Filtering),
                texture(3, SMOOTH, wgpu::TextureViewDimension::D2),
                texture(4, SMOOTH, wgpu::TextureViewDimension::D2Array),
            ],
        });
        let lamps = buffer(device, size_of::<[RawLamp; LAMPS]>());
        let trace = upload(
            device,
            [BANDS as u32, TRACE as u32, 1],
            1,
            wgpu::TextureFormat::R8Unorm,
        );
        let pictures = upload(
            device,
            [SIDE, SIDE, SLOTS],
            PICTURE_LEVELS,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let frames: Vec<_> = (0..EYES)
            .map(|_| buffer(device, size_of::<Frame>()))
            .collect();
        let sheets = pictures.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let groups = frames
            .iter()
            .map(|frame| {
                let parts = [
                    frame.as_entire_binding(),
                    lamps.as_entire_binding(),
                    wgpu::BindingResource::Sampler(&smooth),
                    wgpu::BindingResource::TextureView(&super::whole(&trace)),
                    wgpu::BindingResource::TextureView(&sheets),
                ];
                group(device, &layout, parts)
            })
            .collect();
        Self {
            layout,
            groups,
            frames,
            lamps,
            trace,
            pictures,
            shares: [Vec4::ZERO; SLOTS as usize],
        }
    }

    /// Writes what `eye` sees by, `size` pixels large.
    pub fn eye(&self, queue: &wgpu::Queue, eye: usize, view: &View, size: Vec2, now: &Moment) {
        let (set, sound) = (now.setting, now.sound);
        let see = view.matrix();
        let mut spotmap = [Mat4::IDENTITY; SPOTS];
        for (to, from) in spotmap.iter_mut().zip(now.spotmaps) {
            *to = *from;
        }
        let mood = sound.mood;
        let newest = (sound.head as f32 + 0.5) / TRACE as f32;
        let frame = Frame {
            see,
            back: see.inverse(),
            sunmap: now.sunmap,
            spotmap,
            at: view.at,
            time: now.time,
            sun: set.sun.way.normalize_or(Vec3::Y),
            beams: set.sun.beams,
            sunlight: set.sun.colour,
            sunreach: set.sun.radius,
            skylight: set.sky,
            lamps: now.lamps.len() as u32,
            ground: set.ground,
            airsteps: now.quality.air,
            fog: set.fog.colour,
            density: set.fog.density,
            size: Vec4::new(size.x, size.y, 1.0 / size.x, 1.0 / size.y),
            sound: Vec4::new(sound.low, sound.mid, sound.high, sound.level),
            beat: Vec4::new(sound.beat, sound.phase, sound.count, sound.swell),
            more: Vec4::new(set.fog.height, set.exposure, set.bloom, newest),
            hits: Vec3::from_array(sound.onset).extend(sound.drop),
            course: Vec4::new(sound.calm, sound.build, sound.bright, sound.rough),
            mood: Vec4::new(mood.energy, mood.valence, mood.tempo, 0.0),
            bands: sound.bands,
            shares: self.shares,
            own: set.own,
        };
        queue.write_buffer(&self.frames[eye], 0, bytemuck::bytes_of(&frame));
    }

    /// Writes what both eyes share.
    pub fn shared(&self, queue: &wgpu::Queue, now: &Moment) {
        let mut raw = [RawLamp::zeroed(); LAMPS];
        for (i, (to, lamp)) in raw.iter_mut().zip(now.lamps).enumerate() {
            let map = if i < now.spotmaps.len() {
                i as f32 + 1.0
            } else {
                0.0
            };
            *to = RawLamp {
                at: lamp.at,
                reach: lamp.reach.max(0.01),
                colour: lamp.colour,
                spread: lamp.spread,
                way: lamp.way,
                halo: lamp.halo,
                map: Vec4::new(map, 0.0, 0.0, 0.0),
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

    pub fn picture(&mut self, queue: &wgpu::Queue, slot: usize, picture: &Picture) {
        let slot = slot.min(SLOTS as usize - 1);
        let [right, down] = picture.share();
        self.shares[slot] = Vec4::new(right, down, 1.0, 0.0);

        let mut size = [picture.width, picture.height];
        let mut pixels = picture.pixels.clone();
        for level in 0..PICTURE_LEVELS {
            copy(
                queue,
                &self.pictures,
                [level, slot as u32],
                size,
                4,
                &pixels,
            );
            (size, pixels) = halved(size, &pixels);
        }
    }
}

/// The mean of every four pixels.
fn halved(size: [u32; 2], pixels: &[u8]) -> ([u32; 2], Vec<u8>) {
    let small = size.map(|n| (n / 2).max(1));
    let at = |x: u32, y: u32, c: u32| {
        let (x, y) = (x.min(size[0] - 1), y.min(size[1] - 1));
        u32::from(pixels[((y * size[0] + x) * 4 + c) as usize])
    };
    let mut out = Vec::with_capacity((small[0] * small[1] * 4) as usize);
    for y in 0..small[1] {
        for x in 0..small[0] {
            let (x, y) = (x * 2, y * 2);
            for c in 0..4 {
                let sum = at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c);
                out.push((sum / 4) as u8);
            }
        }
    }
    (small, out)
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
