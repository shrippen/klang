//! The pipelines of ground and plants: into the picture, a mirrored one or a shadow map.

use super::roam::Place;
use super::shape::Sprig;
use crate::pass::{DEPTH, LIGHT};

/// The pipelines of the ground and of the plants.
pub struct Pipes {
    pub ground: wgpu::RenderPipeline,
    pub plants: wgpu::RenderPipeline,
}

/// Where the ground is drawn, what differs between the pipelines.
#[derive(Clone, Copy)]
struct Kind {
    vertex: &'static str,
    /// None: only depth, into a shadow map.
    fragment: Option<&'static str>,
    samples: u32,
}

const PLACE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![4 => Float32x4];
const SPRIG: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4];
const NODE_AT: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x4];

fn each<'a>(
    stride: usize,
    step_mode: wgpu::VertexStepMode,
    attributes: &'a [wgpu::VertexAttribute],
) -> Option<wgpu::VertexBufferLayout<'a>> {
    Some(wgpu::VertexBufferLayout {
        array_stride: stride as u64,
        step_mode,
        attributes,
    })
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    kind: Kind,
    buffers: &[Option<wgpu::VertexBufferLayout>],
    cull: Option<wgpu::Face>,
) -> wgpu::RenderPipeline {
    let throws = kind.fragment.is_none();
    let targets = [Some(LIGHT.into())];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.vertex),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(kind.vertex),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: cull,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: if throws { 2 } else { 0 },
                slope_scale: if throws { 1.5 } else { 0.0 },
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState {
            count: kind.samples,
            ..Default::default()
        },
        fragment: kind.fragment.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Pipes {
    /// `throws`: into a shadow map, else into a picture of `samples` a pixel.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        throws: bool,
        samples: u32,
    ) -> Self {
        let names = if throws {
            [("land_throw", None), ("sprout_throw", None)]
        } else {
            [
                ("land_stand", Some("land_paint")),
                ("sprout", Some("leaf_paint")),
            ]
        };
        let [ground, plants] = names.map(|(vertex, fragment)| Kind {
            vertex,
            fragment,
            samples,
        });
        let node = [each(16, wgpu::VertexStepMode::Instance, &NODE_AT)];
        let sprig = [
            each(size_of::<Sprig>(), wgpu::VertexStepMode::Vertex, &SPRIG),
            each(size_of::<Place>(), wgpu::VertexStepMode::Instance, &PLACE),
        ];
        // A shadow is thrown by both sides of the ground: a ridge towards the sun.
        let back = (!throws).then_some(wgpu::Face::Back);
        Self {
            ground: pipeline(device, shader, layout, ground, &node, back),
            plants: pipeline(device, shader, layout, plants, &sprig, None),
        }
    }
}
