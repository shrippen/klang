//! What draws one scene, pass by pass: its things into a shadow map and lit into the
//! picture, with land, water, clouds and swarms at their places among them.

mod pipelines;

use std::borrow::Cow;

use super::airlight::Filler;
use super::batches::{Batches, Seen, Sifting};
use super::cloud::Clouds;
use super::flock::Flock;
use super::land::{Grounds, Omit, Pictured};
use super::mask::Mask;
use super::sift::Sifter;
use super::store::{Moment, Store};
use super::water::{self, Waters};
use super::{colour, shade};
use crate::light::Sun;
use crate::meter::{Rec, Tally};
use crate::pass::shade::{Shade, Shades};
use crate::props::{Layer, Props};
use crate::quality::Quality;
use crate::scene::Scene;
use crate::view::View;
use pipelines::{Fine, Models, SIDES, Water};

/// A scene's water, and what draws into its mirrored pictures.
struct Wet {
    waters: Waters,
    mirror: Fine,
}

pub struct Painter {
    things: Batches,
    /// None for a scene without sifted groups: it pays nothing.
    sifter: Option<Sifter>,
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
    /// None where the air is clear (`Scene::air`): it pays nothing.
    filler: Option<Filler>,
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
    parts.push(super::airlight::measures().into());
    parts.push(include_str!("../../shaders/airlight_kit.wgsl").into());
    let airy = scene.air() > 0.0;
    if airy || !scene.clouds().is_empty() {
        parts.push(include_str!("../../shaders/knead.wgsl").into());
    }
    if airy {
        let code = scene.shader();
        parts.push(include_str!("../../shaders/airlight.wgsl").into());
        // What a scene does not say of its air: nothing of its own.
        if !code.contains("fn breath(") {
            parts.push(
                "fn breath(at: vec3f, high: f32) -> Breath { return Breath(0., vec3f(0.)); }"
                    .into(),
            );
        }
        if scene.land().is_some() {
            parts.push(include_str!("../../shaders/airgates.wgsl").into());
            if !code.contains("fn overhead(") {
                parts.push("fn overhead(at: vec3f) -> f32 { return 1.; }".into());
            }
        }
    }
    if !scene.clouds().is_empty() {
        parts.push(include_str!("../../shaders/cloud_kit.wgsl").into());
        parts.push(include_str!("../../shaders/cloud.wgsl").into());
    }
    if let Some(land) = scene.land() {
        parts.push(super::land::maps_code(land).into());
        parts.push(include_str!("../../shaders/land.wgsl").into());
        parts.push(include_str!("../../shaders/plant.wgsl").into());
    }
    if !swarms.is_empty() {
        parts.push(include_str!("../../shaders/flock_kit.wgsl").into());
        parts.push(include_str!("../../shaders/flock.wgsl").into());
    }
    if sifts(scene.props()) {
        parts.push(include_str!("../../shaders/sift.wgsl").into());
    }

    parts
}

fn sifts(props: &Props) -> bool {
    props.groups().iter().any(|g| g.sifted())
}

impl Painter {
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
        let cast = pipelines::cast(device, &shader, &layout(&shade::from_layout(device)));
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
            .map(|land| Grounds::new(device, &shader, frame, scene, land, samples))
            .transpose()?;
        let filler = (scene.air() > 0.0).then(|| {
            let maps = shade::layout(device);
            let ground = land.as_ref().map(Grounds::layout);
            Filler::new(device, &shader, [frame, &maps], ground)
        });
        let things = Batches::new(device, scene.props());
        let sifter = sifts(scene.props())
            .then(|| Sifter::new(device, &shader, frame))
            .transpose()?;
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
            filler,
            things,
            sifter,
            parts,
            frame: frame.clone(),
            models,
            fine: Fine::new(device, &shader, &layout, samples),
            shader,
            layout,
            cast,
        })
    }

    /// The things anew, from props whose changes it has not followed.
    pub fn renew(&mut self, device: &wgpu::Device, props: &Props) {
        self.things = Batches::new(device, props);
    }

    /// Leaves parts of the land out (`Grounds::omit`).
    pub fn omit(&mut self, parts: &[Omit]) {
        if let Some(land) = &mut self.land {
            land.omit(parts);
        }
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
        sun: (&Sun, &Shades),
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

    /// Fills the air (`Filler::run`), after the shadow maps.
    pub fn breathe(
        &mut self,
        device: &wgpu::Device,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        maps: &Shade,
    ) {
        if let Some(filler) = &mut self.filler {
            let land = self.land.as_ref().map(Grounds::group);
            let groups = [Some(frame), Some(&maps.airless), land];
            filler.run(device, rec, groups, (&maps.air, maps.spare()));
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

    /// Before eye `eye`'s scene: what of the sifted groups it sees. `frame` is its group 0.
    pub fn sift(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        eye: usize,
        hidden: u32,
    ) {
        if let Some(sifter) = &self.sifter {
            let by = Sifting {
                sifter,
                frame,
                eye,
                hidden,
            };
            self.things.sift(device, queue, rec, by);
        }
    }

    /// Whether the scene has land.
    pub fn grounded(&self) -> bool {
        self.land.is_some()
    }

    /// Whether all the land in sight is there; true without land.
    pub fn whole(&self) -> bool {
        self.land.as_ref().is_none_or(Grounds::whole)
    }

    pub fn cast_far(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        if let Some(land) = &self.land {
            land.cast_far(pass, tally);
        }
    }

    pub fn cast(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, hidden: u32) {
        if let Some(land) = &self.land {
            land.cast(pass, tally);
        }
        pass.set_pipeline(&self.cast);
        self.things.draw(pass, tally, hidden, Seen::All, |layer| {
            layer == Layer::Solid
        });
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
        let wet = self.wet.as_ref().filter(|wet| wet.waters.any_there());
        let Some(wet) = wet else {
            let what = wgpu::RenderPassDescriptor {
                color_attachments: &[Some(colour(to.lit, to.light, fresh))],
                depth_stencil_attachment: Some(fresh_depth(to.depth)),
                ..Default::default()
            };
            rec.pass("scene", what, |pass, tally| {
                to.hide(pass, tally);
                to.bind(pass);
                let by = Samples::Scene(to.eye);
                self.things_into(pass, tally, hidden, &self.fine, by);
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
            self.things_into(pass, tally, hidden, &self.fine, Samples::Scene(to.eye));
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
        // Twice: the depth first, so that each pixel is shaded once. The mirrored pictures
        // are small: there the second round of corners would cost more than it saves. So it
        // would with thin things (`Layer::Unmirrored`): they are drawn once.
        let rounds = match samples {
            Samples::Scene(_) => &[&fine.prime, &fine.solid][..],
            Samples::Mirror => &[&fine.solid][..],
        };
        let drawn = move |layer: Layer| match samples {
            Samples::Scene(_) => true,
            Samples::Mirror => layer != Layer::Unmirrored,
        };
        let seen = match samples {
            Samples::Scene(eye) => Seen::By(eye),
            Samples::Mirror => Seen::All,
        };
        for (round, pipeline) in rounds.iter().enumerate() {
            let primes = round + 1 < rounds.len();
            pass.set_pipeline(pipeline);
            self.things.draw(pass, tally, hidden, seen, |layer| {
                layer != Layer::Sheet && drawn(layer) && !(primes && layer == Layer::Unmirrored)
            });
        }
        let models = self.models.as_ref().and_then(|m| match samples {
            Samples::Scene(_) => Some(&m.draw),
            Samples::Mirror => m.mirror.as_ref(),
        });
        for (pipeline, sides) in models.into_iter().flatten().zip(SIDES) {
            pass.set_pipeline(pipeline);
            self.things.draw_models(pass, tally, hidden, sides, drawn);
        }
        if let Some(land) = &self.land {
            let pictured = match samples {
                Samples::Scene(_) => Pictured::Straight,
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
        self.things.draw(pass, tally, hidden, Seen::All, |layer| {
            layer == Layer::Sheet
        });
    }
}

/// Which pipelines draw: the picture's, or those of a mirrored one.
#[derive(Clone, Copy)]
enum Samples {
    /// This eye's picture.
    Scene(usize),
    Mirror,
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
