//! Sifted groups (`Props::sift`): per eye a compute pass keeps what the eye can see, and the
//! scene's pass draws those alone (`shaders/sift.wgsl`). Mirrored pictures and shadow maps
//! draw them all: they look from elsewhere.

use glam::Vec3;

use super::batches::Load;
use super::store::EYES;
use crate::mesh::Mesh;

const GROUP: u32 = 64;
/// Bytes of the draw's numbers, and where the count of things lies among them.
const ORDER: u64 = 20;
const COUNT_AT: u64 = 4;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct About {
    ball: Ball,
    count: u32,
}

/// The ball round a mesh, and the `hub` its corners share (of a mesh of several pieces the
/// first one's).
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Ball {
    middle: [f32; 3],
    radius: f32,
    hub: [f32; 3],
}

/// The pipeline all sifted groups of a scene share.
pub struct Sifter {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
}

/// What one eye keeps of a group.
struct Kept {
    things: wgpu::Buffer,
    order: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// A sifted group's buffers.
pub struct Sieve {
    about: wgpu::Buffer,
    eyes: [Kept; EYES],
    ball: Ball,
}

/// The smallest ball round the middle of the mesh's box that holds it.
pub fn ball(mesh: &Mesh) -> Ball {
    let spots = || mesh.corners.iter().map(|c| c.at);
    let low = spots().fold(Vec3::INFINITY, Vec3::min);
    let high = spots().fold(Vec3::NEG_INFINITY, Vec3::max);
    let middle = (low + high) / 2.0;
    if !middle.is_finite() {
        return Ball::default();
    }
    Ball {
        middle: middle.to_array(),
        radius: spots().map(|at| at.distance(middle)).fold(0.0, f32::max),
        hub: mesh
            .corners
            .first()
            .map_or(Vec3::ZERO, |c| c.hub)
            .to_array(),
    }
}

impl Sifter {
    /// `shader` is the scene's module with `sift.wgsl`, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sift"),
            entries: &[
                entry(20, storage(true)),
                entry(21, storage(false)),
                entry(22, storage(false)),
                entry(23, wgpu::BufferBindingType::Uniform),
            ],
        });
        let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sift"),
            bind_group_layouts: &[Some(frame), None, Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("sift"),
            layout: Some(&lined),
            module: shader,
            entry_point: Some("sift"),
            compilation_options: Default::default(),
            cache: None,
        });
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(Self { pipeline, layout }),
        }
    }

    /// Buffers to sift the things in `all` (`indices` corners each to draw).
    pub fn sieve(
        &self,
        device: &wgpu::Device,
        all: &wgpu::Buffer,
        indices: u32,
        ball: Ball,
    ) -> Sieve {
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sift"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let about = buffer(
            size_of::<About>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let eyes = std::array::from_fn(|_| {
            let things = buffer(
                all.size(),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,
            );
            let order = super::filled(
                device,
                "sift",
                bytemuck::cast_slice(&[indices, 0, 0, 0, 0u32]),
                wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::INDIRECT
                    | wgpu::BufferUsages::COPY_DST,
            );
            debug_assert_eq!(order.size(), ORDER);
            let parts =
                [(20, all), (21, &things), (22, &order), (23, &about)].map(|(binding, of)| {
                    wgpu::BindGroupEntry {
                        binding,
                        resource: of.as_entire_binding(),
                    }
                });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sift"),
                layout: &self.layout,
                entries: &parts,
            });
            Kept {
                things,
                order,
                group,
            }
        });
        Sieve { about, eyes, ball }
    }

    pub fn pipeline(&self) -> &wgpu::ComputePipeline {
        &self.pipeline
    }
}

impl Sieve {
    /// Before eye `eye` sifts `count` things: none kept yet. The sifting's numbers go by
    /// `load`, as the things do: each frame's orders keep their own.
    pub fn begin(
        &self,
        load: &mut Load,
        orders: &mut wgpu::CommandEncoder,
        eye: usize,
        count: u32,
    ) {
        let about = About {
            ball: self.ball,
            count,
        };
        load.push(&self.about, 0, bytemuck::bytes_of(&about));
        orders.clear_buffer(&self.eyes[eye].order, COUNT_AT, Some(4));
    }

    /// One dispatch; the pipeline and group 0 are bound.
    pub fn sift(&self, pass: &mut wgpu::ComputePass, eye: usize, count: u32) {
        pass.set_bind_group(2, &self.eyes[eye].group, &[]);
        pass.dispatch_workgroups(count.div_ceil(GROUP), 1, 1);
    }

    /// The things kept for eye `eye` and the numbers to draw them by.
    pub fn kept(&self, eye: usize) -> (&wgpu::Buffer, &wgpu::Buffer) {
        (&self.eyes[eye].things, &self.eyes[eye].order)
    }
}
