//! The pipelines that draw a scene's things and models, its sky, sparks and glass: into a
//! shadow map, and lit into the picture.

use std::borrow::Cow;

use crate::mesh::Corner;
use crate::model::{Sides, Vertex};
use crate::pass::{DEPTH, LIGHT, figures, shade};
use crate::props::Thing;

/// Pipelines for one number of samples per pixel.
pub(super) struct Fine {
    pub(super) samples: u32,
    pub(super) solid: wgpu::RenderPipeline,
    /// The same things into the depth alone, before `solid`.
    pub(super) prime: wgpu::RenderPipeline,
    pub(super) sheet: wgpu::RenderPipeline,
    pub(super) sky: wgpu::RenderPipeline,
    pub(super) spark: wgpu::RenderPipeline,
}

/// Pipelines for models, built once a scene has one: others pay nothing. One of each for
/// models seen from the front only, and from both sides.
pub(super) struct Models {
    pub(super) shader: wgpu::ShaderModule,
    pub(super) layout: wgpu::PipelineLayout,
    pub(super) cast: [wgpu::RenderPipeline; 2],
    pub(super) samples: u32,
    pub(super) draw: [wgpu::RenderPipeline; 2],
    /// With one sample a pixel, for the mirrored pictures of water.
    pub(super) mirror: Option<[wgpu::RenderPipeline; 2]>,
}

/// Whether a scene has water.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Water {
    None,
    Some,
}

/// The fragment shader that leaves the colour alone.
const PRIME: &str = "prime";

pub(super) const SIDES: [Sides; 2] = [Sides::Front, Sides::Both];

/// How one pipeline differs from the others.
#[derive(Clone, Copy)]
struct Kind {
    corner: &'static str,
    /// None: only depth is written.
    colour: Option<&'static str>,
    feed: Feed,
    /// None: solid. The blended ones leave depth and distance alone.
    blend: Option<wgpu::BlendState>,
    samples: u32,
}

/// What the vertex shader reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Feed {
    /// Nothing: it makes its corners up.
    Nothing,
    Things,
    /// A model's corners and things, its faces seen from these sides.
    Model(Sides),
}

const CORNER: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3,
    11 => Float32];
const THING: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4];
const VERTEX: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3,
    5 => Float32x3, 6 => Uint16x4, 7 => Float32x4];
const STOOD: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4,
    13 => Float32x4];

/// How far behind a face a pipeline writes its depth, in steps of depth and of the slope:
/// shadows so that nothing shades itself, `prime` so that `solid` still passes where the
/// driver places a corner a bit apart. `solid` then writes the depth as it is.
fn behind(kind: Kind) -> wgpu::DepthBiasState {
    let (constant, slope_scale) = match kind.colour {
        None => (2, 1.5),
        Some(PRIME) => (4, 1.0),
        Some(_) => (0, 0.0),
    };
    wgpu::DepthBiasState {
        constant,
        slope_scale,
        clamp: 0.0,
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    kind: Kind,
) -> wgpu::RenderPipeline {
    let (stride, corner, thing) = match kind.feed {
        Feed::Model(_) => (size_of::<Vertex>(), &VERTEX[..], &STOOD),
        _ => (size_of::<Corner>(), &CORNER[..], &THING),
    };
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: stride as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: corner,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Thing>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: thing,
        }),
    ];
    let things = kind.feed != Feed::Nothing;
    let culled = things && kind.blend.is_none() && kind.feed != Feed::Model(Sides::Both);
    let writes = match kind.blend {
        _ if kind.colour == Some(PRIME) => wgpu::ColorWrites::empty(),
        Some(_) => wgpu::ColorWrites::COLOR,
        None => wgpu::ColorWrites::ALL,
    };
    let targets = [Some(wgpu::ColorTargetState {
        format: LIGHT,
        blend: kind.blend,
        write_mask: writes,
    })];
    let spark = kind.blend.is_some() && !things;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(kind.corner),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(kind.corner),
            compilation_options: Default::default(),
            buffers: if things { &buffers } else { &[] },
        },
        primitive: wgpu::PrimitiveState {
            topology: if spark {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            cull_mode: culled.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(things && kind.blend.is_none()),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: behind(kind),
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
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> Self {
        let make = |corner, colour, feed, blend| {
            let kind = Kind {
                corner,
                colour: Some(colour),
                feed,
                blend,
                samples,
            };
            pipeline(device, shader, layout, kind)
        };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Self {
            samples,
            solid: make("stand", "solid", Feed::Things, None),
            prime: make("stand", PRIME, Feed::Things, None),
            sheet: make("stand", "glass", Feed::Things, over),
            sky: make("whole", "heaven", Feed::Nothing, None),
            spark: make("fly", "sparkle", Feed::Nothing, over),
        }
    }
}

impl Models {
    pub(super) fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        parts: &[Cow<'static, str>],
        samples: u32,
        water: Water,
    ) -> Result<Self, String> {
        let mut parts: Vec<&str> = parts.iter().map(|p| p.as_ref()).collect();
        parts.push(include_str!("../../../shaders/model.wgsl"));
        let shader = crate::pass::shader(device, "models", &parts)?;
        let bones = figures::layout(device);
        let layout = |second: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("models"),
                bind_group_layouts: &[Some(frame), Some(second), Some(&bones)],
                immediate_size: 0,
            })
        };
        let cast_layout = layout(&shade::from_layout(device));
        let layout = layout(&shade::layout(device));
        let cast = SIDES.map(|sides| {
            let kind = Kind {
                corner: "model_throw",
                colour: None,
                feed: Feed::Model(sides),
                blend: None,
                samples: 1,
            };
            pipeline(device, &shader, &cast_layout, kind)
        });
        let draw = Self::drawn(device, &shader, &layout, samples);
        let mirror = (water == Water::Some).then(|| Self::drawn(device, &shader, &layout, 1));
        Ok(Self {
            shader,
            layout,
            cast,
            samples,
            draw,
            mirror,
        })
    }

    pub(super) fn drawn(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        samples: u32,
    ) -> [wgpu::RenderPipeline; 2] {
        SIDES.map(|sides| {
            let kind = Kind {
                corner: "model_stand",
                colour: Some("model_paint"),
                feed: Feed::Model(sides),
                blend: None,
                samples,
            };
            pipeline(device, shader, layout, kind)
        })
    }
}

/// What throws the solid things into a shadow map.
pub(super) fn cast(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    let kind = Kind {
        corner: "throw_",
        colour: None,
        feed: Feed::Things,
        blend: None,
        samples: 1,
    };
    pipeline(device, shader, layout, kind)
}
