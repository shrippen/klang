//! Whether a picture shows anything: a small sample of it, read back without waiting.
//!
//! ```text
//!  view ──record──▶ 64x64, every n-th pixel ──ask──▶ .. a frame or two .. ──read──▶ Light
//! ```

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Pixels a side of the sample: 4096 in all, whatever the picture's size.
const SIDE: u32 = 64;
/// Of the sample; `SIDE` of its rows need no padding.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES: u64 = (SIDE * SIDE * 4) as u64;
/// Brightness, 0..255, above which a pixel stands out from a dark card (about 36).
const SEEN: f32 = 24.0;
/// So many of the pixels must, for the picture to show something.
const SHARE: f32 = 0.01;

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
    copier: wgpu::util::TextureBlitter,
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
            // takes single pixels, so bright lines are not averaged away
            copier: wgpu::util::TextureBlitter::new(device, FORMAT),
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
        self.copier
            .copy(&self.device, encoder, picture, &self.small);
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
            let (pixels, _) = data.as_chunks::<4>();
            let seen = pixels.iter().filter(|p| brightness(p) > SEEN).count();
            match seen as f32 > pixels.len() as f32 * SHARE {
                true => Light::Lit,
                false => Light::Dark,
            }
        });
        self.out.unmap();
        self.marks = Marks::Free;
        light
    }
}

/// As the eye weighs the colours (Rec. 709).
fn brightness(pixel: &[u8; 4]) -> f32 {
    let [r, g, b, _] = pixel.map(f32::from);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
