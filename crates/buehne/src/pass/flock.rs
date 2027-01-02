//! A scene's swarms on the card: their particles, stepped once a frame for all eyes, and the
//! pipelines that draw them (`shaders/flock.wgsl`).
//!
//! ```text
//!  time ──► Clock ──► About (per swarm) ──► stir (compute) ──► grains ─┬─► matter  in the
//!  quality.swarms ──► share, glides ──┘     steps of 1/60 s            │   scene pass
//!                                                                      └─► light   after it,
//!                                                                          reads its depth
//! ```

use bytemuck::{Pod, Zeroable};

use super::painter::Lit;
use super::store;
use super::{DEPTH, LIGHT, colour, sheet, whole};
use crate::meter::{Rec, Tally};
use crate::quality::Quality;
use crate::scene::{Body, Swarm};

/// Seconds of one step, whatever the frame rate.
const STEP: f64 = 1.0 / 60.0;
/// Steps one frame takes at most: below 15 frames a second, and after a pause, time is lost.
const MOST_STEPS: u32 = 4;
/// Share of a step by which the summed time may fall short of it: rounding.
const SLACK: f64 = 0.01;
/// Particles of one swarm at most.
const MOST_GRAINS: u32 = 1 << 20;
/// `Grain` in the shader.
const GRAIN_BYTES: u64 = 48;
/// `stir`'s workgroup.
const GROUP: u32 = 64;
/// Seconds in which the share of living particles goes from all to none.
const GLIDE: f32 = 1.0;
/// Share of a swarm that fades at the border of the living.
const BAND: f32 = 0.1;
/// Radii of its own over which light fades into a surface.
const SOFT: f32 = 2.0;

/// `About` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct About {
    swarm: u32,
    count: u32,
    first: u32,
    steps: u32,
    step: f32,
    ahead: f32,
    shown: f32,
    band: f32,
    soft: f32,
    samples: u32,
    pad: [u32; 2],
}

/// Which steps a frame takes, and how far its picture is ahead of the last one.
#[derive(Default)]
struct Clock {
    last: Option<f32>,
    passed: f64,
    done: u32,
}

#[derive(Clone, Copy)]
struct Ticks {
    first: u32,
    steps: u32,
    ahead: f32,
    seconds: f32,
}

impl Clock {
    /// On to the scene's `time`. Where it stands or jumps back, nothing moves.
    fn go(&mut self, time: f32) -> Ticks {
        let since = match self.last.replace(time) {
            Some(last) => f64::from(time) - f64::from(last),
            // The first frame takes a step: something is there at once.
            None => STEP,
        };
        let seconds = since.clamp(0.0, f64::from(MOST_STEPS) * STEP);
        self.passed += seconds;

        let first = self.done;
        self.done = (self.passed / STEP + SLACK).floor() as u32;
        Ticks {
            first,
            steps: (self.done - first).min(MOST_STEPS),
            ahead: (self.passed - f64::from(self.done) * STEP) as f32,
            seconds: seconds as f32,
        }
    }
}

/// One swarm.
struct Herd {
    count: u32,
    body: Body,
    about: wgpu::Buffer,
    step: wgpu::BindGroup,
    draw: wgpu::BindGroup,
    /// Stepped and drawn this frame.
    alive: u32,
}

/// What draws them, for one number of samples per pixel.
struct Draw {
    samples: u32,
    matter: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    /// Group 1 of `light`: the scene's depth, and the clouds before it.
    behind: wgpu::BindGroupLayout,
}

pub struct Flock {
    herds: Vec<Herd>,
    stir: wgpu::ComputePipeline,
    frame: wgpu::BindGroupLayout,
    read: wgpu::BindGroupLayout,
    draw: Draw,
    clock: Clock,
    /// Stands for the clouds where there are none: nothing lies anywhere.
    none: wgpu::TextureView,
    /// Share of the particles alive; None before the first frame.
    share: Option<f32>,
}

/// Group 2: the particles and `About`.
fn herd_layout(device: &wgpu::Device, read_only: bool) -> wgpu::BindGroupLayout {
    let seen = if read_only {
        wgpu::ShaderStages::VERTEX_FRAGMENT
    } else {
        wgpu::ShaderStages::COMPUTE
    };
    let entry = |binding, ty, visibility| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let grains = wgpu::BufferBindingType::Storage { read_only };
    let grains_seen = if read_only {
        wgpu::ShaderStages::VERTEX
    } else {
        seen
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("herd"),
        entries: &[
            entry(0, grains, grains_seen),
            entry(1, wgpu::BufferBindingType::Uniform, seen),
        ],
    })
}

impl Herd {
    fn new(
        device: &wgpu::Device,
        swarm: &Swarm,
        step: &wgpu::BindGroupLayout,
        draw: &wgpu::BindGroupLayout,
    ) -> Self {
        let count = swarm.count.min(MOST_GRAINS);
        // Zeroed by wgpu: all unborn.
        let grains = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grains"),
            size: u64::from(count.max(1)) * GRAIN_BYTES,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let about = store::buffer(device, size_of::<About>());
        let group = |layout| {
            let parts = [grains.as_entire_binding(), about.as_entire_binding()];
            store::group(device, layout, parts)
        };
        Self {
            count,
            body: swarm.body,
            step: group(step),
            draw: group(draw),
            about,
            alive: 0,
        }
    }
}

fn lined(device: &wgpu::Device, groups: &[Option<&wgpu::BindGroupLayout>]) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("flock"),
        bind_group_layouts: groups,
        immediate_size: 0,
    })
}

/// The pipeline of one body: quads from `vertex`, coloured by `fragment`.
fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    body: Body,
    samples: u32,
) -> wgpu::RenderPipeline {
    let (vertex, fragment) = match body {
        Body::Solid => ("fleck", "matter"),
        Body::Light if samples > 1 => ("glint", "shimmer"),
        Body::Light => ("glint", "shimmer_one"),
    };
    let plus = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let added = wgpu::BlendState {
        color: plus,
        alpha: plus,
    };
    // Stuff is drawn into the scene's pass; light into its finished picture. Neither writes
    // alpha: the distance there stays the scene's.
    let solid = body == Body::Solid;
    let depth = wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: Default::default(),
        bias: Default::default(),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: solid.then_some(depth),
        multisample: wgpu::MultisampleState {
            count: if solid { samples } else { 1 },
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT,
                blend: (!solid).then_some(added),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Draw {
    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        read: &wgpu::BindGroupLayout,
        samples: u32,
    ) -> Self {
        let entry = |binding, sample_type, multisampled| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled,
            },
            count: None,
        };
        let number = wgpu::TextureSampleType::Float { filterable: false };
        let behind = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("behind"),
            entries: &[
                entry(0, wgpu::TextureSampleType::Depth, samples > 1),
                entry(1, number, false),
                entry(2, number, false),
            ],
        });
        // The maps hold the air's volume (`airlight`).
        let maps = super::shade::layout(device);
        let plain = lined(device, &[Some(frame), Some(&maps), Some(read)]);
        let deep = lined(
            device,
            &[Some(frame), Some(&maps), Some(read), Some(&behind)],
        );
        Self {
            samples,
            matter: pipeline(device, shader, &plain, Body::Solid, samples),
            light: pipeline(device, shader, &deep, Body::Light, samples),
            behind,
        }
    }
}

impl Flock {
    /// `shader` is the scene's whole module, `frame` the layout of group 0.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        frame: &wgpu::BindGroupLayout,
        swarms: &[Swarm],
        samples: u32,
    ) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let (write, read) = (herd_layout(device, false), herd_layout(device, true));
        let layout = lined(device, &[Some(frame), None, Some(&write)]);
        let stir = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("stir"),
            layout: Some(&layout),
            module: shader,
            entry_point: Some("stir"),
            compilation_options: Default::default(),
            cache: None,
        });
        let herds = swarms.iter();
        let flock = Self {
            herds: herds
                .map(|swarm| Herd::new(device, swarm, &write, &read))
                .collect(),
            stir,
            draw: Draw::new(device, shader, frame, &read, samples),
            frame: frame.clone(),
            read,
            clock: Clock::default(),
            none: whole(&sheet(device, [1, 1], LIGHT, 1, 1)),
            share: None,
        };
        match pollster::block_on(scope.pop()) {
            Some(error) => Err(error.to_string()),
            None => Ok(flock),
        }
    }

    /// Changes the samples per pixel. The particles stay.
    pub fn refine(&mut self, device: &wgpu::Device, shader: &wgpu::ShaderModule, samples: u32) {
        if self.draw.samples != samples {
            self.draw = Draw::new(device, shader, &self.frame, &self.read, samples);
        }
    }

    /// Takes the particles on to the scene's `time`: once a frame, before any eye draws.
    pub fn stir(
        &mut self,
        queue: &wgpu::Queue,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        time: f32,
        quality: &Quality,
    ) {
        let ticks = self.clock.go(time);
        let goal = quality.swarms.clamp(0.0, 1.0);
        let most = ticks.seconds / GLIDE;
        let share = self
            .share
            .map_or(goal, |s| s + (goal - s).clamp(-most, most));
        self.share = Some(share);

        for (i, herd) in self.herds.iter_mut().enumerate() {
            let band = (herd.count as f32 * BAND).max(1.0);
            let shown = share * (herd.count as f32 + band);
            herd.alive = (shown.ceil() as u32).min(herd.count);
            let about = About {
                swarm: i as u32,
                count: herd.alive,
                first: ticks.first,
                steps: ticks.steps,
                step: STEP as f32,
                ahead: ticks.ahead,
                shown,
                band,
                soft: if quality.air > 0 { SOFT } else { 0.0 },
                samples: self.draw.samples,
                pad: [0; 2],
            };
            queue.write_buffer(&herd.about, 0, bytemuck::bytes_of(&about));
        }
        if ticks.steps == 0 {
            return;
        }
        rec.compute("herd", |pass, tally| {
            pass.set_pipeline(&self.stir);
            pass.set_bind_group(0, frame, &[]);
            for herd in self.herds.iter().filter(|h| h.alive > 0) {
                pass.set_bind_group(2, &herd.step, &[]);
                pass.dispatch_workgroups(herd.alive.div_ceil(GROUP), 1, 1);
                tally.grains += u64::from(herd.alive);
            }
        });
    }

    fn herds_of(&self, body: Body) -> impl Iterator<Item = &Herd> {
        let living = move |h: &&Herd| h.body == body && h.alive > 0;
        self.herds.iter().filter(living)
    }

    fn quads(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, body: Body) {
        for herd in self.herds_of(body) {
            pass.set_bind_group(2, &herd.draw, &[]);
            pass.draw(0..4, 0..herd.alive);
            tally.draw(2, u64::from(herd.alive));
        }
    }

    /// The solid ones, within the scene's pass. Group 0 is bound.
    pub fn matter(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally) {
        if self.herds_of(Body::Solid).next().is_none() {
            return;
        }
        pass.set_pipeline(&self.draw.matter);
        self.quads(pass, tally, Body::Solid);
    }

    /// The light ones, added to the scene's finished picture, hidden by its depth and
    /// dimmed by what the clouds marched there (`veil`: what they take and where).
    pub fn light(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        lit: Lit,
        veil: Option<[&wgpu::TextureView; 2]>,
    ) {
        if self.herds_of(Body::Light).next().is_none() {
            return;
        }
        let [veil, reach] = veil.unwrap_or([&self.none; 2]);
        let parts = [lit.depth, veil, reach].map(wgpu::BindingResource::TextureView);
        let behind = store::group(device, &self.draw.behind, parts);
        let kept = colour(lit.to, None, wgpu::LoadOp::Load);
        let what = wgpu::RenderPassDescriptor {
            color_attachments: &[Some(kept)],
            ..Default::default()
        };
        rec.pass("swarm", what, |pass, tally| {
            pass.set_pipeline(&self.draw.light);
            pass.set_bind_group(0, lit.frame, &[]);
            pass.set_bind_group(1, lit.maps, &[]);
            pass.set_bind_group(3, &behind, &[]);
            self.quads(pass, tally, Body::Light);
        });
    }
}

#[cfg(test)]
mod tests;
