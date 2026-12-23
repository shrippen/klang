//! The passes that draw a scene's things: into a shadow map, and lit into the picture.

use std::borrow::Cow;

use super::batches::Batches;
use super::cloud::Clouds;
use super::figures;
use super::flock::Flock;
use super::{DEPTH, LIGHT, shade};
use crate::mesh::Corner;
use crate::meter::{Rec, Tally};
use crate::model::{Sides, Vertex};
use crate::props::{Layer, Props, Thing};
use crate::quality::Quality;
use crate::scene::Scene;

/// Pipelines for one number of samples per pixel.
struct Fine {
    samples: u32,
    solid: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    spark: wgpu::RenderPipeline,
}

/// Pipelines for models, built once a scene has one: others pay nothing. One of each for
/// models seen from the front only, and from both sides.
struct Models {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    cast: [wgpu::RenderPipeline; 2],
    samples: u32,
    draw: [wgpu::RenderPipeline; 2],
}

const SIDES: [Sides; 2] = [Sides::Front, Sides::Both];

pub struct Solid {
    things: Batches,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    cast: wgpu::RenderPipeline,
    fine: Fine,
    /// None for a scene without swarms: it pays nothing.
    flock: Option<Flock>,
    /// None for a scene without clouds: it pays nothing.
    clouds: Option<Clouds>,
    /// The shader's parts, and the frame's layout: to build `models` from.
    parts: Vec<Cow<'static, str>>,
    frame: wgpu::BindGroupLayout,
    models: Option<Models>,
}

/// One eye's finished scene, for what is added to it.
#[derive(Clone, Copy)]
pub struct Lit<'a> {
    pub eye: usize,
    /// Group 0 of this eye.
    pub frame: &'a wgpu::BindGroup,
    pub depth: &'a wgpu::TextureView,
    pub to: &'a wgpu::TextureView,
}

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

const CORNER: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3];
const THING: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4];
const VERTEX: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3, 4 => Float32x3,
    5 => Float32x3, 6 => Uint16x4, 7 => Float32x4];
const STOOD: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    8 => Float32x4, 9 => Float32x4, 10 => Float32x4, 11 => Float32x4, 12 => Float32x4,
    13 => Float32x4];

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
            sheet: make("stand", "glass", Feed::Things, over),
            sky: make("whole", "heaven", Feed::Nothing, None),
            spark: make("fly", "sparkle", Feed::Nothing, over),
        }
    }
}

impl Models {
    fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        parts: &[Cow<'static, str>],
        samples: u32,
    ) -> Result<Self, String> {
        let mut parts: Vec<&str> = parts.iter().map(|p| p.as_ref()).collect();
        parts.push(include_str!("../../shaders/model.wgsl"));
        let shader = super::shader(device, "models", &parts)?;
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
        Ok(Self {
            shader,
            layout,
            cast,
            samples,
            draw,
        })
    }

    fn drawn(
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

impl Solid {
    pub fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        scene: &dyn Scene,
        samples: u32,
    ) -> Result<Self, String> {
        let (code, swarms) = (scene.shader(), scene.swarms());
        let mut parts: Vec<Cow<'static, str>> = vec![
            include_str!("../../shaders/kernel.wgsl").into(),
            include_str!("../../shaders/draw.wgsl").into(),
            include_str!("../../shaders/shade.wgsl").into(),
            code,
        ];
        if !scene.clouds().is_empty() {
            parts.push(include_str!("../../shaders/cloud_kit.wgsl").into());
            parts.push(include_str!("../../shaders/cloud.wgsl").into());
        }
        if !swarms.is_empty() {
            parts.push(include_str!("../../shaders/flock_kit.wgsl").into());
            parts.push(include_str!("../../shaders/flock.wgsl").into());
        }
        let text: Vec<&str> = parts.iter().map(|p| p.as_ref()).collect();
        let shader = super::shader(device, "scene", &text)?;
        let layout = |second: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("scene"),
                bind_group_layouts: &[Some(frame), Some(second)],
                immediate_size: 0,
            })
        };
        let casts = Kind {
            corner: "throw_",
            colour: None,
            feed: Feed::Things,
            blend: None,
            samples: 1,
        };
        let cast = pipeline(device, &shader, &layout(&shade::from_layout(device)), casts);
        let layout = layout(&shade::layout(device));
        let flock = (!swarms.is_empty())
            .then(|| Flock::new(device, &shader, frame, swarms, samples))
            .transpose()?;
        let clouds = (!scene.clouds().is_empty())
            .then(|| Clouds::new(device, &shader, frame, scene.clouds()))
            .transpose()?;
        let things = Batches::new(device, scene.props());
        let models = things
            .models()
            .then(|| Models::new(device, frame, &parts, samples))
            .transpose()?;
        Ok(Self {
            flock,
            clouds,
            things,
            parts,
            frame: frame.clone(),
            models,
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
        if let Some(flock) = &mut self.flock {
            flock.refine(device, &self.shader, samples);
        }
        if let Some(models) = self.models.as_mut().filter(|m| m.samples != samples) {
            models.draw = Models::drawn(device, &models.shader, &models.layout, samples);
            models.samples = samples;
        }
    }

    /// Takes the scene's changes to the card (`Batches::follow`), before anything is drawn.
    pub fn follow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        orders: &mut wgpu::CommandEncoder,
        props: &Props,
    ) {
        self.things.follow(device, queue, orders, props);
        // The first model of a scene that began without one.
        if self.models.is_none() && self.things.models() {
            let samples = self.fine.samples;
            self.models = Models::new(device, &self.frame, &self.parts, samples)
                .inspect_err(|why| log::error!("stage: models: {why}"))
                .ok();
        }
    }

    /// The swarms' steps up to `time` (`Flock::stir`).
    pub fn stir(
        &mut self,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        time: f32,
        quality: &Quality,
    ) {
        if let Some(flock) = &mut self.flock {
            flock.stir(queue, rec, frame, time, quality);
        }
    }

    /// The light in the clouds (`Clouds::bake`), after the shadow maps.
    pub fn bake(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        groups: [&wgpu::BindGroup; 2],
        sizes: &[[u32; 2]],
        quality: &Quality,
    ) {
        if let Some(clouds) = &mut self.clouds {
            clouds.bake(device, queue, rec, groups, sizes, quality);
        }
    }

    /// What comes after the scene's pass: the clouds, then the swarms of light, dimmed where
    /// they are behind the clouds' stuff.
    pub fn light(&self, device: &wgpu::Device, rec: &mut Rec, lit: Lit) {
        if let Some(clouds) = &self.clouds {
            clouds.draw(device, rec, lit.eye, lit.frame, lit.depth, lit.to);
        }
        if let Some(flock) = &self.flock {
            let veil = self.clouds.as_ref().and_then(|c| c.veil(lit.eye));
            flock.light(device, rec, lit, veil);
        }
    }

    pub fn sent(&mut self) {
        self.things.sent();
    }

    pub fn cast(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32) {
        pass.set_pipeline(&self.cast);
        self.things
            .draw(pass, tally, hidden, |layer| layer == Layer::Solid);
        let Some(models) = &self.models else { return };
        for (pipeline, sides) in models.cast.iter().zip(SIDES) {
            pass.set_pipeline(pipeline);
            self.things
                .draw_models(pass, tally, hidden, sides, |layer| layer == Layer::Solid);
        }
    }

    /// The whole scene for one eye. Groups 0 and 1 are bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32, sparks: u32) {
        pass.set_pipeline(&self.fine.solid);
        self.things
            .draw(pass, tally, hidden, |layer| layer != Layer::Sheet);
        if let Some(models) = &self.models {
            for (pipeline, sides) in models.draw.iter().zip(SIDES) {
                pass.set_pipeline(pipeline);
                self.things
                    .draw_models(pass, tally, hidden, sides, |_| true);
            }
        }
        pass.set_pipeline(&self.fine.sky);
        pass.draw(0..3, 0..1);
        tally.draw(1, 1);
        if sparks > 0 {
            pass.set_pipeline(&self.fine.spark);
            pass.draw(0..4, 0..sparks);
            tally.draw(2, u64::from(sparks));
        }
        if let Some(flock) = &self.flock {
            flock.matter(pass, tally);
        }
        pass.set_pipeline(&self.fine.sheet);
        self.things
            .draw(pass, tally, hidden, |layer| layer == Layer::Sheet);
    }
}
