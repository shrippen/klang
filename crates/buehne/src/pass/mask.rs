//! The rim of a headset's picture that its lens never shows: laid into the depth first,
//! so nothing behind it is shaded.

use glam::{Vec2, vec2};

use super::store::EYES;
use super::{DEPTH, LIGHT};
use crate::meter::Tally;
use crate::view::Lens;

/// Corners as near as anything can be; the colour is not written.
const SHADER: &str = "
@vertex fn rim(@location(0) at: vec2f) -> @builtin(position) vec4f { return vec4f(at, 0., 1.); }
@fragment fn none() -> @location(0) vec4f { return vec4f(0.); }
";
const CORNER: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];

pub struct Mask {
    shader: wgpu::ShaderModule,
    pipeline: wgpu::RenderPipeline,
    samples: u32,
    /// The corners of each eye's triangles; none: nothing is hidden.
    eyes: [Option<(wgpu::Buffer, u32)>; EYES],
}

/// Where the tangents `at` lie in a picture of `lens`: -1..1, y up.
fn placed(lens: Lens, at: Vec2) -> Vec2 {
    let wide = vec2(lens.right - lens.left, lens.up - lens.down);
    let off = vec2(lens.right + lens.left, lens.up + lens.down);
    (at * 2.0 - off) / wide
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    samples: u32,
) -> wgpu::RenderPipeline {
    let corners = wgpu::VertexBufferLayout {
        array_stride: size_of::<Vec2>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &CORNER,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("mask"),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("rim"),
            compilation_options: Default::default(),
            buffers: &[Some(corners)],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("none"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: LIGHT,
                blend: None,
                write_mask: wgpu::ColorWrites::empty(),
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Mask {
    pub fn new(device: &wgpu::Device, samples: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mask"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        Self {
            pipeline: pipeline(device, &shader, samples),
            shader,
            samples,
            eyes: Default::default(),
        }
    }

    /// Changes the samples per pixel.
    pub fn refine(&mut self, device: &wgpu::Device, samples: u32) {
        if self.samples != samples {
            self.samples = samples;
            self.pipeline = pipeline(device, &self.shader, samples);
        }
    }

    /// Takes eye `eye`'s triangles, in the tangents of its `lens`.
    pub fn set(&mut self, device: &wgpu::Device, eye: usize, lens: Lens, rim: &[Vec2]) {
        let Some(slot) = self.eyes.get_mut(eye) else {
            return;
        };
        let corners: Vec<Vec2> = rim.iter().map(|&at| placed(lens, at)).collect();
        *slot = (!corners.is_empty()).then(|| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mask"),
                size: size_of_val(&corners[..]) as u64,
                usage: wgpu::BufferUsages::VERTEX,
                mapped_at_creation: true,
            });
            if let Ok(mut to) = buffer.get_mapped_range_mut(..) {
                to.copy_from_slice(bytemuck::cast_slice(&corners));
            }
            buffer.unmap();
            (buffer, corners.len() as u32)
        });
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, tally: &mut Tally, eye: usize) {
        let Some((corners, count)) = self.eyes.get(eye).and_then(Option::as_ref) else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.draw(0..*count, 0..1);
        tally.draw(u64::from(*count / 3), 1);
    }
}
