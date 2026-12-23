//! The passes that draw a scene's things: into a shadow map, and lit into the picture.

use wgpu::util::DeviceExt;

use super::store::Store;
use super::{DEPTH, LIGHT, shade};
use crate::mesh::Corner;
use crate::meter::Tally;
use crate::props::{Layer, Props, Thing};
use crate::scene::Scene;

struct Batch {
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
    things: wgpu::Buffer,
    indices: u32,
    count: u32,
    layer: Layer,
    part: u32,
}

/// Pipelines for one number of samples per pixel.
struct Fine {
    samples: u32,
    solid: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    spark: wgpu::RenderPipeline,
}

pub struct Solid {
    batches: Vec<Batch>,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    cast: wgpu::RenderPipeline,
    fine: Fine,
}

/// How one pipeline differs from the others.
#[derive(Clone, Copy)]
struct Kind {
    corner: &'static str,
    /// None: only depth is written.
    colour: Option<&'static str>,
    things: bool,
    /// None: solid. The blended ones leave depth and distance alone.
    blend: Option<wgpu::BlendState>,
    samples: u32,
}

const CORNER: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3];
const THING: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4];

pub fn fresh_depth(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(1.0),
            store: wgpu::StoreOp::Store,
        }),
        stencil_ops: None,
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    kind: Kind,
) -> wgpu::RenderPipeline {
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &CORNER,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Thing>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &THING,
        }),
    ];
    let writes = match kind.blend {
        Some(_) => wgpu::ColorWrites::COLOR,
        None => wgpu::ColorWrites::ALL,
    };
    let targets = [Some(wgpu::ColorTargetState {
        format: LIGHT,
        blend: kind.blend,
        write_mask: writes,
    })];
    let spark = kind.blend.is_some() && !kind.things;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.corner),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(kind.corner),
            compilation_options: Default::default(),
            buffers: if kind.things { &buffers } else { &[] },
        },
        primitive: wgpu::PrimitiveState {
            topology: if spark {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            cull_mode: (kind.things && kind.blend.is_none()).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(kind.things && kind.blend.is_none()),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: if kind.colour.is_none() { 2 } else { 0 },
                slope_scale: if kind.colour.is_none() { 1.5 } else { 0.0 },
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState {
            count: kind.samples,
            ..Default::default()
        },
        fragment: kind.colour.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Fine {
    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> Self {
        let make = |corner, colour, things, blend| {
            let kind = Kind {
                corner,
                colour: Some(colour),
                things,
                blend,
                samples,
            };
            pipeline(device, shader, layout, kind)
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Self {
            samples,
            solid: make("stand", "solid", true, None),
            sheet: make("stand", "glass", true, over),
            sky: make("whole", "heaven", false, None),
            spark: make("fly", "sparkle", false, over),
        }
    }
}

impl Solid {
    pub fn new(
        device: &wgpu::Device,
        store: &Store,
        scene: &dyn Scene,
        samples: u32,
    ) -> Result<Self, String> {
        let parts = [
            include_str!("../../shaders/kernel.wgsl"),
            include_str!("../../shaders/draw.wgsl"),
            include_str!("../../shaders/shade.wgsl"),
            &scene.shader(),
        ];
        let shader = super::shader(device, "scene", &parts)?;
        let layout = |second: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("scene"),
                bind_group_layouts: &[Some(&store.layout), Some(second)],
                immediate_size: 0,
            })
        };
        let casts = Kind {
            corner: "throw_",
            colour: None,
            things: true,
            blend: None,
            samples: 1,
        };
        let cast = pipeline(device, &shader, &layout(&shade::from_layout(device)), casts);
        let layout = layout(&shade::layout(device));
        Ok(Self {
            batches: batches(device, scene.props()),
            fine: Fine::new(device, &shader, &layout, samples),
            shader,
            layout,
            cast,
        })
    }

    /// Changes the samples per pixel.
    pub fn refine(&mut self, device: &wgpu::Device, samples: u32) {
        if self.fine.samples != samples {
            self.fine = Fine::new(device, &self.shader, &self.layout, samples);
        }
    }

    fn put(
        &self,
        pass: &mut wgpu::RenderPass,
        tally: &mut Tally,
        hidden: u32,
        wanted: impl Fn(Layer) -> bool,
    ) {
        let seen = |b: &&Batch| wanted(b.layer) && hidden >> b.part.min(31) & 1 == 0;
        for batch in self.batches.iter().filter(seen) {
            pass.set_vertex_buffer(0, batch.corners.slice(..));
            pass.set_vertex_buffer(1, batch.things.slice(..));
            pass.set_index_buffer(batch.order.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..batch.indices, 0, 0..batch.count);
            tally.draw(u64::from(batch.indices / 3), u64::from(batch.count));
        }
    }

    pub fn cast(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32) {
        pass.set_pipeline(&self.cast);
        self.put(pass, tally, hidden, |layer| layer == Layer::Solid);
    }

    /// The whole scene for one eye. Groups 0 and 1 are bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32, sparks: u32) {
        pass.set_pipeline(&self.fine.solid);
        self.put(pass, tally, hidden, |layer| layer != Layer::Sheet);
        pass.set_pipeline(&self.fine.sky);
        pass.draw(0..3, 0..1);
        tally.draw(1, 1);
        if sparks > 0 {
            pass.set_pipeline(&self.fine.spark);
            pass.draw(0..4, 0..sparks);
            tally.draw(2, u64::from(sparks));
        }
        pass.set_pipeline(&self.fine.sheet);
        self.put(pass, tally, hidden, |layer| layer == Layer::Sheet);
    }
}

fn batches(device: &wgpu::Device, props: Props) -> Vec<Batch> {
    let buffer = |bytes: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("things"),
            contents: bytes,
            usage,
        })
    };
    props
        .groups
        .iter()
        .map(|group| Batch {
            corners: buffer(
                bytemuck::cast_slice(&group.mesh.corners),
                wgpu::BufferUsages::VERTEX,
            ),
            order: buffer(
                bytemuck::cast_slice(&group.mesh.order),
                wgpu::BufferUsages::INDEX,
            ),
            things: buffer(
                bytemuck::cast_slice(&group.things),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: group.mesh.order.len() as u32,
            count: group.things.len() as u32,
            layer: group.layer,
            part: group.part,
        })
        .collect()
}
