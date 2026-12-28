//! Whether a picture shows anything: a small sample of it, read back without waiting.
//!
//! ```text
//!  view ──record──▶ 64x64, the brightest of each cell ──ask──▶ .. a frame or two .. ──read──▶ Light
//! ```
//!
//! The brightest, not an average or one pixel: a thin line must count.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Cells a side of the sample: 4096 in all, whatever the picture's size.
const SIDE: u32 = 64;
/// Of the sample; `SIDE` of its rows need no padding.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES: u64 = (SIDE * SIDE * 4) as u64;
/// The strongest colour channel, 0..255, above which a pixel can be made out on a dark card.
/// Low on purpose: in doubt a preset is not dropped.
const SEEN: u8 = 10;
/// So many cells must, for the picture to show something: a line an eighth of its width.
const LIT: usize = 8;
/// Over each cell: the strongest channel of its pixels. `SIDE` is put in front. The
/// coordinates of `textureLoad` are signed: naga's bounds check of unsigned ones does not
/// validate on a device without its own.
const BRIGHTEST: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex
fn corners(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let at = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(at * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn brightest(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let size = textureDimensions(picture);
    let cell = vec2u(place.xy);
    let low = cell * size / SIDE;
    let high = max((cell + 1u) * size / SIDE, low + 1u);
    var top = vec3f(0.0);
    for (var y = low.y; y < high.y; y++) {
        for (var x = low.x; x < high.x; x++) {
            top = max(top, textureLoad(picture, vec2i(vec2u(x, y)), 0).rgb);
        }
    }
    return vec4f(max(top.r, max(top.g, top.b)));
}
";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    /// Practically black.
    Dark,
    Lit,
}

#[derive(PartialEq)]
enum Marks {
    Free,
    Written,
    Asked,
}

/// Looks at one picture at a time.
pub(crate) struct Glance {
    device: wgpu::Device,
    brightest: wgpu::RenderPipeline,
    sample: wgpu::Texture,
    /// Of the whole sample, made once.
    small: wgpu::TextureView,
    out: wgpu::Buffer,
    marks: Marks,
    there: Arc<AtomicBool>,
}

impl Glance {
    pub(crate) fn new(device: &wgpu::Device) -> Glance {
        let sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("milkdrop glance"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("milkdrop glance"),
            size: BYTES,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let small = sample.create_view(&Default::default());
        Glance {
            small,
            device: device.clone(),
            brightest: pipeline(device),
            sample,
            out,
            marks: Marks::Free,
            there: Arc::default(),
        }
    }

    /// No look is under way: `record` takes one.
    pub(crate) fn free(&self) -> bool {
        self.marks == Marks::Free
    }

    /// Adds a look at `picture` to `encoder`; nothing while one is under way.
    pub(crate) fn record(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &wgpu::TextureView,
    ) {
        if !self.free() {
            return;
        }
        self.reduce(encoder, picture);
        let into = wgpu::TexelCopyBufferInfo {
            buffer: &self.out,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 4),
                rows_per_image: None,
            },
        };
        encoder.copy_texture_to_buffer(self.sample.as_image_copy(), into, self.sample.size());
        self.marks = Marks::Written;
    }

    /// Draws the sample of `picture`.
    fn reduce(&self, encoder: &mut wgpu::CommandEncoder, picture: &wgpu::TextureView) {
        let bound = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("milkdrop glance"),
            layout: &self.brightest.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(picture),
            }],
        });
        let to = wgpu::RenderPassColorAttachment {
            view: &self.small,
            depth_slice: None,
            resolve_target: None,
            ops: Default::default(),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("milkdrop glance"),
            color_attachments: &[Some(to)],
            ..Default::default()
        });
        pass.set_pipeline(&self.brightest);
        pass.set_bind_group(0, &bound, &[]);
        pass.draw(0..3, 0..1);
    }

    /// After the encoder was submitted.
    pub(crate) fn ask(&mut self) {
        if self.marks != Marks::Written {
            return;
        }
        let there = self.there.clone();
        self.out
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |done| {
                there.store(done.is_ok(), Ordering::Release);
            });
        self.marks = Marks::Asked;
    }

    /// What the last look saw, once it is known: after the device was polled.
    pub(crate) fn read(&mut self) -> Option<Light> {
        if self.marks != Marks::Asked {
            return None;
        }
        if !self.there.swap(false, Ordering::Acquire) {
            return None;
        }
        let light = self.out.slice(..).get_mapped_range().ok().map(|data| {
            let (cells, _) = data.as_chunks::<4>();
            match cells.iter().filter(|cell| cell[0] > SEEN).count() < LIT {
                true => Light::Dark,
                false => Light::Lit,
            }
        });
        self.out.unmap();
        self.marks = Marks::Free;
        light
    }
}

fn pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let code = format!("const SIDE = {SIDE}u;{BRIGHTEST}");
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("milkdrop glance"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("milkdrop glance"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("corners"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("brightest"),
            compilation_options: Default::default(),
            targets: &[Some(FORMAT.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
