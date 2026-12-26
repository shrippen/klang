//! The passes that draw a scene's things: into a shadow map, and lit into the picture.

use std::borrow::Cow;

use super::batches::Batches;
use super::cloud::Clouds;
use super::figures;
use super::flock::Flock;
use super::land::{Grounds, Pictured};
use super::mask::Mask;
use super::store::{Moment, Store};
use super::water::{self, Waters};
use super::{DEPTH, LIGHT, colour, shade};
use crate::light::Sun;
use crate::mesh::Corner;
use crate::meter::{Rec, Tally};
use crate::model::{Sides, Vertex};
use crate::props::{Layer, Props, Thing};
use crate::quality::Quality;
use crate::scene::Scene;
use crate::view::View;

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
    /// With one sample a pixel, for the mirrored pictures of water.
    mirror: Option<[wgpu::RenderPipeline; 2]>,
}

/// A scene's water, and what draws into its mirrored pictures.
struct Wet {
    waters: Waters,
    mirror: Fine,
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
    /// None for a scene without water: it pays nothing.
    wet: Option<Wet>,
    /// None for a scene without land: it pays nothing.
    land: Option<Grounds>,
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

/// Where one eye's scene is drawn: `light` takes what `lit` holds, if that has several
/// samples a pixel.
#[derive(Clone, Copy)]
pub struct Canvas<'a> {
    pub eye: usize,
    /// Group 0 of this eye, and group 1.
    pub groups: [&'a wgpu::BindGroup; 2],
    pub store: &'a Store,
    pub lit: &'a wgpu::TextureView,
    pub light: Option<&'a wgpu::TextureView>,
    pub depth: &'a wgpu::TextureView,
    /// A headset's: what no lens shows.
    pub mask: Option<&'a Mask>,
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
        water: Water,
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

/// The scene's WGSL: the core's files, what it says, and what it has need of.
fn parts(scene: &dyn Scene) -> Vec<Cow<'static, str>> {
    let (code, swarms) = (scene.shader(), scene.swarms());
    let mut parts: Vec<Cow<'static, str>> = vec![
        include_str!("../../shaders/kernel.wgsl").into(),
        include_str!("../../shaders/draw.wgsl").into(),
        include_str!("../../shaders/shade.wgsl").into(),
        code,
    ];
    let waters = scene.waters();
    if waters.is_empty() {
        parts.push(include_str!("../../shaders/dry.wgsl").into());
    } else {
        parts.push(water::constants(waters).into());
        parts.push(include_str!("../../shaders/water_kit.wgsl").into());
        parts.push(include_str!("../../shaders/water.wgsl").into());
    }
    if !scene.clouds().is_empty() {
        parts.push(include_str!("../../shaders/cloud_kit.wgsl").into());
        parts.push(include_str!("../../shaders/cloud.wgsl").into());
    }
    if scene.land().is_some() {
        parts.push(include_str!("../../shaders/land.wgsl").into());
        parts.push(include_str!("../../shaders/plant.wgsl").into());
    }
    if !swarms.is_empty() {
        parts.push(include_str!("../../shaders/flock_kit.wgsl").into());
        parts.push(include_str!("../../shaders/flock.wgsl").into());
    }

    parts
}

impl Solid {
    pub fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        scene: &dyn Scene,
        samples: u32,
    ) -> Result<Self, String> {
        let (swarms, waters) = (scene.swarms(), scene.waters());
        let parts = parts(scene);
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
        let wet = (!waters.is_empty())
            .then(|| {
                let mirror = Fine::new(device, &shader, &layout, 1);
                let waters = Waters::new(device, &shader, frame, waters, samples)?;
                Ok::<_, String>(Wet { waters, mirror })
            })
            .transpose()?;
        let land = scene
            .land()
            .map(|land| Grounds::new(device, &shader, frame, land, waters, samples))
            .transpose()?;
        let things = Batches::new(device, scene.props());
        let water = if wet.is_some() {
            Water::Some
        } else {
            Water::None
        };
        let models = things
            .models()
            .then(|| Models::new(device, frame, &parts, samples, water))
            .transpose()?;
        Ok(Self {
            flock,
            clouds,
            wet,
            land,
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
        if let Some(wet) = &mut self.wet {
            wet.waters.refine(device, samples);
        }
        if let Some(land) = &mut self.land {
            land.refine(device, samples);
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
            let water = if self.wet.is_some() {
                Water::Some
            } else {
                Water::None
            };
            self.models = Models::new(device, &self.frame, &self.parts, samples, water)
                .inspect_err(|why| log::error!("stage: models: {why}"))
                .ok();
        }
    }

    /// What of the land this frame draws, for all `views` (`Grounds::roam`).
    pub fn roam(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        views: &[View],
        sun: &Sun,
        quality: &Quality,
    ) {
        if let Some(land) = &mut self.land {
            land.roam(device, queue, views, sun, quality);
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
        if let Some(wet) = &mut self.wet {
            wet.waters.fit(device, sizes, quality);
        }
    }

    /// The numbers of what eye `eye`'s water mirrors (`Waters::tell`).
    pub fn tell(&self, queue: &wgpu::Queue, eye: usize, view: &View, size: [u32; 2], now: &Moment) {
        if let Some(wet) = &self.wet {
            wet.waters.tell(queue, eye, view, size, now);
        }
    }

    /// Eye `eye` sees from `view` after all (`Waters::turn`).
    pub fn turn(&self, queue: &wgpu::Queue, eye: usize, view: &View) {
        if let Some(wet) = &self.wet {
            wet.waters.turn(queue, eye, view);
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

    /// Gives back what is as large as the eyes; the next frame makes it anew.
    pub fn release(&mut self) {
        if let Some(clouds) = &mut self.clouds {
            clouds.release();
        }
        if let Some(wet) = &mut self.wet {
            wet.waters.release();
        }
    }

    pub fn sent(&mut self) {
        self.things.sent();
    }

    pub fn cast(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32) {
        if let Some(land) = &self.land {
            land.cast(pass, tally);
        }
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

    /// The whole scene for one eye; water between what is solid and what is seen through.
    pub fn paint(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        to: Canvas,
        hidden: u32,
        sparks: u32,
    ) {
        let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let Some(wet) = &self.wet else {
            let what = wgpu::RenderPassDescriptor {
                color_attachments: &[Some(colour(to.lit, to.light, fresh))],
                depth_stencil_attachment: Some(fresh_depth(to.depth)),
                ..Default::default()
            };
            rec.pass("scene", what, |pass, tally| {
                to.hide(pass, tally);
                to.bind(pass);
                self.things_into(pass, tally, hidden, &self.fine, Samples::Scene);
                self.matter(pass, tally);
                self.seen_through(pass, tally, hidden, sparks, &self.fine);
            });
            return;
        };
        let Some(below) = wet.waters.below(to.eye) else {
            return;
        };
        self.mirror(device, rec, wet, to, hidden, sparks);

        // Several samples are resolved into `below`, one is copied there.
        let mut into = colour(to.lit, None, fresh);
        into.resolve_target = to.light.map(|_| below);
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(into)],
            depth_stencil_attachment: Some(fresh_depth(to.depth)),
            ..Default::default()
        };
        rec.pass("scene", what, |pass, tally| {
            to.hide(pass, tally);
            to.bind(pass);
            self.things_into(pass, tally, hidden, &self.fine, Samples::Scene);
            self.matter(pass, tally);
        });
        if to.light.is_none() {
            let size = below.texture().size();
            let (from, into) = (to.lit.texture(), below.texture());
            rec.orders
                .copy_texture_to_texture(from.as_image_copy(), into.as_image_copy(), size);
        }

        let mut depth = fresh_depth(to.depth);
        if let Some(ops) = &mut depth.depth_ops {
            ops.load = wgpu::LoadOp::Load;
        }
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(colour(to.lit, to.light, wgpu::LoadOp::Load))],
            depth_stencil_attachment: Some(depth),
            ..Default::default()
        };
        rec.pass("water", what, |pass, tally| {
            to.bind(pass);
            wet.waters.draw(pass, to.eye);
            tally.draw(1, 1);
            self.seen_through(pass, tally, hidden, sparks, &self.fine);
        });
    }

    /// The scene as each level of water mirrors it, without swarms and clouds.
    fn mirror(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        wet: &Wet,
        to: Canvas,
        hidden: u32,
        sparks: u32,
    ) {
        let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        for (numbers, view, depth) in wet.waters.mirrors(to.eye) {
            let frame = to.store.bound(device, numbers);
            let what = wgpu::RenderPassDescriptor {
                color_attachments: &[Some(colour(view, None, fresh))],
                depth_stencil_attachment: Some(fresh_depth(depth)),
                ..Default::default()
            };
            rec.pass("mirror", what, |pass, tally| {
                pass.set_bind_group(0, &frame, &[]);
                pass.set_bind_group(1, to.groups[1], &[]);
                self.things_into(pass, tally, hidden, &wet.mirror, Samples::Mirror);
                self.seen_through(pass, tally, hidden, sparks, &wet.mirror);
            });
        }
    }

    /// The solid things and the sky.
    fn things_into(
        &self,
        pass: &mut wgpu::RenderPass,
        tally: &mut Tally,
        hidden: u32,
        fine: &Fine,
        samples: Samples,
    ) {
        pass.set_pipeline(&fine.solid);
        self.things
            .draw(pass, tally, hidden, |layer| layer != Layer::Sheet);
        let models = self.models.as_ref().and_then(|m| match samples {
            Samples::Scene => Some(&m.draw),
            Samples::Mirror => m.mirror.as_ref(),
        });
        for (pipeline, sides) in models.into_iter().flatten().zip(SIDES) {
            pass.set_pipeline(pipeline);
            self.things
                .draw_models(pass, tally, hidden, sides, |_| true);
        }
        if let Some(land) = &self.land {
            let pictured = match samples {
                Samples::Scene => Pictured::Straight,
                Samples::Mirror => Pictured::Mirrored,
            };
            land.draw(pass, tally, pictured);
        }
        pass.set_pipeline(&fine.sky);
        pass.draw(0..3, 0..1);
        tally.draw(1, 1);
    }

    /// The solid particles of swarms.
    fn matter(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        if let Some(flock) = &self.flock {
            flock.matter(pass, tally);
        }
    }

    /// Sparks, then glass.
    fn seen_through(
        &self,
        pass: &mut wgpu::RenderPass,
        tally: &mut Tally,
        hidden: u32,
        sparks: u32,
        fine: &Fine,
    ) {
        if sparks > 0 {
            pass.set_pipeline(&fine.spark);
            pass.draw(0..4, 0..sparks);
            tally.draw(2, u64::from(sparks));
        }
        pass.set_pipeline(&fine.sheet);
        self.things
            .draw(pass, tally, hidden, |layer| layer == Layer::Sheet);
    }
}

/// Which pipelines draw: the picture's, or those of a mirrored one.
#[derive(Clone, Copy)]
enum Samples {
    Scene,
    Mirror,
}

/// Whether a scene has water.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Water {
    None,
    Some,
}

impl Canvas<'_> {
    /// Before anything else, so that nothing behind the mask is shaded.
    fn hide(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        if let Some(mask) = self.mask {
            mask.draw(pass, tally, self.eye);
        }
    }

    fn bind(&self, pass: &mut wgpu::RenderPass) {
        for (i, group) in (0..).zip(self.groups) {
            pass.set_bind_group(i, group, &[]);
        }
    }
}
