//! What happens to the picture once the scene is drawn: corners, glow, development.

use super::store::{self, SMOOTH, Store};
use super::{LIGHT, colour, shade, sheet, whole};
use crate::meter::Rec;
use crate::pass::shade::Shade;

/// The distances the corners were drawn for: `drawn`'s own numbers, so none is lost.
const FARS: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// How open each place is (`corners` in `after.wgsl`), in the fineness of the distances.
const OPEN: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Sizes of the glow, each half the one before: how far bright things spill over.
const GLOWS: u32 = 6;

pub struct After {
    layout: wgpu::BindGroupLayout,
    corners: wgpu::RenderPipeline,
    first: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    develop: wgpu::RenderPipeline,
    none: wgpu::TextureView,
}

/// A pipeline that runs the fragment shader `entry` over the whole picture.
pub fn covering(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("cover"),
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
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The corners' pipeline: `covering`, with the distances as a second picture.
fn cornering(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let to = |format: wgpu::TextureFormat| Some(format.into());
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("corners"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("cover"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("corners"),
            compilation_options: Default::default(),
            targets: &[to(OPEN), to(FARS)],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// The textures of one eye.
pub struct Trail {
    drawn: wgpu::TextureView,
    corners: wgpu::TextureView,
    fars: wgpu::TextureView,
    glow: Vec<wgpu::TextureView>,
    on_drawn: wgpu::BindGroup,
    /// Read glow level i.
    on_glow: Vec<wgpu::BindGroup>,
    on_all: wgpu::BindGroup,
}

impl After {
    pub fn new(
        device: &wgpu::Device,
        store: &Store,
        target: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let two = wgpu::TextureViewDimension::D2;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("after"),
            entries: &[0, 1, 2, 3].map(|i| store::texture(i, SMOOTH, two)),
        });
        let kit = super::airlight::kit();
        let parts = [
            include_str!("../../shaders/kernel.wgsl"),
            &kit,
            include_str!("../../shaders/after.wgsl"),
        ];
        let shader = super::shader(device, "after", &parts)?;
        let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("after"),
            bind_group_layouts: &[
                Some(&store.layout),
                Some(&shade::layout(device)),
                Some(&layout),
            ],
            immediate_size: 0,
        });
        let make = |entry, format, blend| covering(device, &lined, &shader, entry, format, blend);
        let plus = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let added = Some(wgpu::BlendState {
            color: plus,
            alpha: plus,
        });
        Ok(Self {
            corners: cornering(device, &lined, &shader),
            first: make("first", LIGHT, None),
            down: make("down", LIGHT, None),
            up: make("up", LIGHT, added),
            develop: make("develop", target, None),
            none: whole(&sheet(device, [1, 1], LIGHT, 1, 1)),
            layout,
        })
    }

    /// `drawn` is the lit picture, `size` its pixels.
    pub fn trail(
        &self,
        device: &wgpu::Device,
        drawn: &wgpu::TextureView,
        size: [u32; 2],
        corners: bool,
    ) -> Trail {
        let half = size.map(|n| n.div_ceil(2));
        let small = if corners { half } else { [1, 1] };
        let corners = whole(&sheet(device, small, OPEN, 1, 1));
        let fars = whole(&sheet(device, small, FARS, 1, 1));
        let levels = GLOWS.min(half[0].min(half[1]).max(1).ilog2() + 1);
        let glows = sheet(device, half, LIGHT, 1, levels);
        let glow: Vec<_> = (0..levels)
            .map(|level| {
                glows.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let bind = |parts: [&wgpu::TextureView; 4]| {
            let parts = parts.map(wgpu::BindingResource::TextureView);
            store::group(device, &self.layout, parts)
        };
        Trail {
            on_drawn: bind([drawn, &self.none, &self.none, &self.none]),
            on_glow: glow
                .iter()
                .map(|level| bind([level, &self.none, &self.none, &self.none]))
                .collect(),
            on_all: bind([drawn, &corners, &glow[0], &fars]),
            drawn: drawn.clone(),
            corners,
            fars,
            glow,
        }
    }

    /// The corners and the glow of the drawn picture: what development puts together.
    pub fn light(
        &self,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        shade: &Shade,
        trail: &Trail,
        corners: bool,
    ) {
        if corners {
            let groups = [frame, &shade.group, &trail.on_drawn];
            let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
            let to = [&trail.corners, &trail.fars].map(|to| colour(to, None, fresh));
            cover(rec, "corners", &self.corners, groups, to);
        }
        let mut step = |name: &'static str,
                        pipeline: &wgpu::RenderPipeline,
                        from: &wgpu::BindGroup,
                        to: &wgpu::TextureView| {
            full(rec, name, pipeline, [frame, &shade.group, from], to);
        };
        step("glow", &self.first, &trail.on_drawn, &trail.glow[0]);
        for i in 1..trail.glow.len() {
            step("glow", &self.down, &trail.on_glow[i - 1], &trail.glow[i]);
        }
        // Added onto what the way down left there.
        for i in (1..trail.glow.len()).rev() {
            add(
                rec,
                &self.up,
                [frame, &shade.group, &trail.on_glow[i]],
                &trail.glow[i - 1],
            );
        }
    }

    pub fn develop(
        &self,
        rec: &mut Rec,
        frame: &wgpu::BindGroup,
        shade: &Shade,
        trail: &Trail,
        target: &wgpu::TextureView,
    ) {
        let groups = [frame, &shade.group, &trail.on_all];
        full(rec, "develop", &self.develop, groups, target);
    }
}

impl Trail {
    /// The lit picture, the corners and the largest glow.
    pub fn parts(&self) -> [&wgpu::TextureView; 4] {
        [&self.drawn, &self.corners, &self.glow[0], &self.fars]
    }
}

/// A pass over the whole of `to`, reading `groups`.
pub fn full(
    rec: &mut Rec,
    name: &'static str,
    pipeline: &wgpu::RenderPipeline,
    groups: [&wgpu::BindGroup; 3],
    to: &wgpu::TextureView,
) {
    let fresh = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
    cover(rec, name, pipeline, groups, [colour(to, None, fresh)]);
}

fn add(
    rec: &mut Rec,
    pipeline: &wgpu::RenderPipeline,
    groups: [&wgpu::BindGroup; 3],
    to: &wgpu::TextureView,
) {
    let kept = colour(to, None, wgpu::LoadOp::Load);
    cover(rec, "glow", pipeline, groups, [kept]);
}

fn cover<const N: usize>(
    rec: &mut Rec,
    name: &'static str,
    pipeline: &wgpu::RenderPipeline,
    groups: [&wgpu::BindGroup; 3],
    to: [wgpu::RenderPassColorAttachment; N],
) {
    let to = to.map(Some);
    let what = wgpu::RenderPassDescriptor {
        color_attachments: &to,
        ..Default::default()
    };
    rec.pass(name, what, |pass, tally| {
        pass.set_pipeline(pipeline);
        for (i, group) in (0..).zip(groups) {
            pass.set_bind_group(i, group, &[]);
        }
        pass.draw(0..3, 0..1);
        tally.draw(1, 1);
    });
}
