//! A scene's clouds on the card (`shaders/cloud.wgsl`): their light, baked once a frame for
//! all eyes, and the march along each eye's rays, laid onto its picture.
//!
//! ```text
//!  shadow maps ─► bake ─► grids of light ─┐
//!  tufts (noise) ─────────────────────────┼─► march (half size) ─► veil, reach ─► lay
//!  the eye's depth ───────────────────────┘                                  onto the light
//! ```
//! A scene without clouds has none of this.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::store;
use super::{LIGHT, colour, sheet, whole};
use crate::meter::Rec;
use crate::quality::Quality;
use crate::scene::{CLOUDS, Cloud};

/// Voxels to each side of the noise.
const TUFTS: u32 = 64;
/// Its workgroup, and the bake's.
const GROUP: u32 = 4;
/// Voxels to a side of a box's grid of light, beyond the steps of the quality.
const SIDE_BEYOND: u32 = 8;
/// The fewest voxels along any side of a grid.
const FEWEST: u32 = 4;
/// No box is thinner than this.
const THINNEST: f32 = 0.01;
/// Where the rays of the veil end and their stuff lies.
const REACH: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const NOISE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// `Body` and `Bodies` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Body {
    at: Vec3,
    off: u32,
    half: Vec3,
    pad: u32,
    grid: [u32; 3],
    pad2: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Bodies {
    count: u32,
    steps: u32,
    pad: [u32; 2],
    body: [Body; CLOUDS],
}

/// The grid of a box of `half` size: about `side`³ voxels, as near to cubes as fits.
fn grid(half: Vec3, side: u32) -> [u32; 3] {
    let size = half * 2.0;
    let cell = (size.x * size.y * size.z).cbrt() / side as f32;
    size.to_array()
        .map(|long| ((long / cell).round() as u32).clamp(FEWEST, 2 * side))
}

/// The boxes as the card is told, and the size of the atlas their grids take.
fn bodies(boxes: &[Cloud], steps: u32) -> (Bodies, [u32; 3]) {
    let mut all = Bodies::zeroed();
    all.count = boxes.len().min(CLOUDS) as u32;
    all.steps = steps;
    let mut atlas = [FEWEST, FEWEST, 0];
    for (to, from) in all.body.iter_mut().zip(boxes) {
        let half = from.half.abs().max(Vec3::splat(THINNEST));
        let grid = grid(half, steps + SIDE_BEYOND);
        *to = Body {
            at: from.at,
            off: atlas[2],
            half,
            pad: 0,
            grid,
            pad2: 0,
        };
        atlas = [
            atlas[0].max(grid[0]),
            atlas[1].max(grid[1]),
            atlas[2] + grid[2],
        ];
    }
    atlas[2] = atlas[2].max(FEWEST);
    (all, atlas)
}

/// One kind of pipeline for a depth of several samples a pixel, and one for a single one.
struct Pair {
    layout: [wgpu::BindGroupLayout; 2],
    pipeline: [wgpu::RenderPipeline; 2],
}

/// The grids of light, for one number of steps.
struct Light {
    steps: u32,
    atlas: [u32; 3],
    view: wgpu::TextureView,
    bake: wgpu::BindGroup,
}

/// What one eye marched.
struct Sheets {
    size: [u32; 2],
    veil: wgpu::TextureView,
    reach: wgpu::TextureView,
}

pub struct Clouds {
    boxes: Vec<Cloud>,
    bodies: wgpu::Buffer,
    tufts: wgpu::TextureView,
    wrap: wgpu::Sampler,
    /// Until the noise is made: the first frame does it.
    knead: Option<(wgpu::ComputePipeline, wgpu::BindGroup)>,
    bake_layout: wgpu::BindGroupLayout,
    bake: wgpu::ComputePipeline,
    march: Pair,
    lay: Pair,
    light: Option<Light>,
    eyes: Vec<Sheets>,
    /// The eyes' depth has several samples a pixel.
    many: bool,
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

/// The entry of binding `n` as `cloud_kit.wgsl` and `cloud.wgsl` declare it.
fn bound(n: u32, visibility: wgpu::ShaderStages, many: bool) -> wgpu::BindGroupLayoutEntry {
    let stored = |format, view_dimension| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension,
    };
    let read = |sample_type, view_dimension, multisampled| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled,
    };
    let (solid, flat) = (
        wgpu::TextureViewDimension::D3,
        wgpu::TextureViewDimension::D2,
    );
    let ty = match n {
        0 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        1 | 4 => read(store::SMOOTH, solid, false),
        2 => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        3 => stored(LIGHT, solid),
        5 => stored(NOISE, solid),
        6 => read(wgpu::TextureSampleType::Depth, flat, many),
        _ => read(
            wgpu::TextureSampleType::Float { filterable: false },
            flat,
            false,
        ),
    };
    entry(n, visibility, ty)
}

fn layout(
    device: &wgpu::Device,
    visibility: wgpu::ShaderStages,
    bindings: &[u32],
    many: bool,
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&n| bound(n, visibility, many))
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cloud"),
        entries: &entries,
    })
}

/// A bind group of `parts`, each at its binding.
fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    parts: &[(u32, wgpu::BindingResource)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = parts
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cloud"),
        layout,
        entries: &entries,
    })
}

fn lined(
    device: &wgpu::Device,
    groups: [Option<&wgpu::BindGroupLayout>; 3],
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("cloud"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

fn compute(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    entry: &str,
) -> wgpu::ComputePipeline {
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(layout),
        module: shader,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// A pass over the whole picture: the fragment shader `entry`, writing `targets`.
fn covering(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    entry: &str,
    targets: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("lid"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Pair {
    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        bindings: &[u32],
        entries: [&str; 2],
        targets: &[Option<wgpu::ColorTargetState>],
    ) -> Self {
        let layout_of = |many| layout(device, wgpu::ShaderStages::FRAGMENT, bindings, many);
        let layout = [layout_of(true), layout_of(false)];
        let pipeline = [0, 1].map(|i| {
            let lined = lined(device, [Some(frame), None, Some(&layout[i])]);
            covering(device, shader, &lined, entries[i], targets)
        });
        Self { layout, pipeline }
    }
}

/// The veil is added where its stuff scatters, the picture dimmed by what does not come
/// through; the distance in its alpha stays.
fn over() -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState {
        format: LIGHT,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::SrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        }),
        write_mask: wgpu::ColorWrites::COLOR,
    })
}

fn solid(device: &wgpu::Device, size: [u32; 3], format: wgpu::TextureFormat) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cloud"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    whole(&texture)
}

impl Clouds {
    /// `shader` is the scene's whole module, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        boxes: &[Cloud],
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let stage = wgpu::ShaderStages::COMPUTE;
        let knead_layout = layout(device, stage, &[5], false);
        let bake_layout = layout(device, stage, &[0, 1, 2, 3], false);
        let tufts = solid(device, [TUFTS; 3], NOISE);
        let knead = compute(
            device,
            shader,
            &lined(device, [None, None, Some(&knead_layout)]),
            "knead",
        );
        let kneaded = group(
            device,
            &knead_layout,
            &[(5, wgpu::BindingResource::TextureView(&tufts))],
        );
        let maps = super::shade::layout(device);
        let bake = compute(
            device,
            shader,
            &lined(device, [Some(frame), Some(&maps), Some(&bake_layout)]),
            "bake",
        );

        let plain = |format| {
            Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })
        };
        let march = Pair::new(
            device,
            shader,
            frame,
            &[0, 1, 2, 4, 6],
            ["march_many", "march_one"],
            &[plain(LIGHT), plain(REACH)],
        );
        let lay = Pair::new(
            device,
            shader,
            frame,
            &[0, 4, 6, 7, 8],
            ["lay_many", "lay_one"],
            &[over()],
        );
        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clouds = Self {
            boxes: boxes.to_vec(),
            bodies: store::buffer(device, size_of::<Bodies>()),
            tufts,
            wrap,
            knead: Some((knead, kneaded)),
            bake_layout,
            bake,
            march,
            lay,
            light: None,
            eyes: Vec::new(),
            many: true,
        };
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(clouds),
        }
    }

    /// Makes what is as large as the eyes and as fine as the quality, where it is not yet.
    fn fit(&mut self, device: &wgpu::Device, sizes: &[[u32; 2]], atlas: [u32; 3], steps: u32) {
        if self.light.as_ref().is_none_or(|l| l.steps != steps) {
            let view = solid(device, atlas, LIGHT);
            let bake = group(
                device,
                &self.bake_layout,
                &[
                    (0, self.bodies.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(&self.tufts)),
                    (2, wgpu::BindingResource::Sampler(&self.wrap)),
                    (3, wgpu::BindingResource::TextureView(&view)),
                ],
            );
            self.light = Some(Light {
                steps,
                atlas,
                view,
                bake,
            });
        }
        for (eye, &full) in sizes.iter().enumerate() {
            let size = full.map(|n| n.div_ceil(2));
            if self.eyes.get(eye).is_some_and(|e| e.size == size) {
                continue;
            }
            self.eyes.truncate(eye);
            self.eyes.push(Sheets {
                size,
                veil: whole(&sheet(device, size, LIGHT, 1, 1)),
                reach: whole(&sheet(device, size, REACH, 1, 1)),
            });
        }
    }

    /// Gives back the eyes' textures and the light's; `fit` makes them anew.
    pub fn release(&mut self) {
        self.eyes.clear();
        self.light = None;
    }

    /// The light in the boxes as it stands: once a frame, after the shadow maps, before any
    /// eye draws. `sizes`: the eyes' pictures; `frame` and `maps`: groups 0 and 1.
    pub fn bake(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        [frame, maps]: [&wgpu::BindGroup; 2],
        sizes: &[[u32; 2]],
        quality: &Quality,
    ) {
        self.many = quality.samples > 1;
        let steps = quality.haze.max(1);
        let (all, atlas) = bodies(&self.boxes, steps);
        queue.write_buffer(&self.bodies, 0, bytemuck::bytes_of(&all));
        self.fit(device, sizes, atlas, steps);
        let Some(light) = &self.light else { return };

        let knead = self.knead.take();
        rec.compute("cloud light", |pass, _| {
            if let Some((pipeline, group)) = &knead {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(2, group, &[]);
                pass.dispatch_workgroups(TUFTS / GROUP, TUFTS / GROUP, TUFTS / GROUP);
            }
            pass.set_pipeline(&self.bake);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, maps, &[]);
            pass.set_bind_group(2, &light.bake, &[]);
            let [x, y, z] = light.atlas.map(|n| n.div_ceil(GROUP));
            pass.dispatch_workgroups(x, y, z);
        });
    }

    /// Marches eye `eye` and lays it onto its lit picture `to`, hidden by its `depth`.
    pub fn draw(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        eye: usize,
        frame: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        to: &wgpu::TextureView,
    ) {
        let (Some(light), Some(sheets)) = (&self.light, self.eyes.get(eye)) else {
            return;
        };
        let at = usize::from(!self.many);
        let view = wgpu::BindingResource::TextureView;
        let marched = group(
            device,
            &self.march.layout[at],
            &[
                (0, self.bodies.as_entire_binding()),
                (1, view(&self.tufts)),
                (2, wgpu::BindingResource::Sampler(&self.wrap)),
                (4, view(&light.view)),
                (6, view(depth)),
            ],
        );
        let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let targets = [&sheets.veil, &sheets.reach].map(|t| Some(colour(t, None, fresh)));
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &targets,
            ..Default::default()
        };
        rec.pass("cloud march", what, |pass, tally| {
            pass.set_pipeline(&self.march.pipeline[at]);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(2, &marched, &[]);
            pass.draw(0..3, 0..1);
            tally.draw(1, 1);
        });

        let laid = group(
            device,
            &self.lay.layout[at],
            &[
                (0, self.bodies.as_entire_binding()),
                (4, view(&light.view)),
                (6, view(depth)),
                (7, view(&sheets.veil)),
                (8, view(&sheets.reach)),
            ],
        );
        let kept = colour(to, None, wgpu::LoadOp::Load);
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(kept)],
            ..Default::default()
        };
        rec.pass("cloud lay", what, |pass, tally| {
            pass.set_pipeline(&self.lay.pipeline[at]);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(2, &laid, &[]);
            pass.draw(0..3, 0..1);
            tally.draw(1, 1);
        });
    }

    /// What eye `eye` marched: the veil and where its stuff lies.
    pub fn veil(&self, eye: usize) -> Option<[&wgpu::TextureView; 2]> {
        self.eyes.get(eye).map(|e| [&e.veil, &e.reach])
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;

    #[test]
    fn grids_follow_the_boxes_and_lie_behind_each_other() {
        assert_eq!(grid(Vec3::ONE, 48), [48; 3]);
        let layer = grid(vec3(40.0, 1.0, 40.0), 48);
        assert_eq!((layer[0], layer[2]), (96, 96));
        assert!(layer[1] >= FEWEST && layer[1] < 16, "{layer:?}");

        let one = Cloud {
            at: Vec3::ZERO,
            half: Vec3::ZERO,
        };
        let (all, atlas) = bodies(&[one; 12], 16);
        assert_eq!(all.count, CLOUDS as u32);
        assert!(all.body[0].half.min_element() > 0.0);
        let last = all.body[CLOUDS - 1];
        assert_eq!(last.off + last.grid[2], atlas[2]);
        assert_eq!(all.body[1].off, all.body[0].grid[2]);
    }
}
