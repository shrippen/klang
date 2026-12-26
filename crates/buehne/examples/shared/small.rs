//! What the examples of small pictures share (`swarm.rs`, `clouds.rs`): a song, and sheets
//! of pictures.
// Each of them uses a part.
#![allow(dead_code)]

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::sound::{BANDS, Heard};
use klang_buehne::stage::FORMAT;
use klang_buehne::wgpu;

/// Beats a second.
const BEATS: f32 = 2.0;

/// A steady beat, a wandering melody.
pub fn heard(time: f32) -> Heard {
    let beat = (time * BEATS).fract();
    let low = (1.0 - beat).powi(3);
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        let n = i as f32;
        let wander = 0.5 + 0.45 * (time * (1.3 + n * 0.17) + n * 2.1).sin();
        *band = (wander * wander * (1.0 - n * 0.012) + low * (1.0 - n / 8.0).max(0.0)).min(1.0);
    }
    Heard {
        level: 0.4 + 0.5 * low,
        low,
        mid: 0.5 + 0.4 * (time * 1.7).sin(),
        high: (1.0 - (time * BEATS * 2.0).fract()).powi(3),
        beats: (time * BEATS) as i32,
        bands,
        running: true,
    }
}

/// `tiles`, `size` pixels each, in rows of `columns`.
pub fn sheet(path: &Path, size: [u32; 2], columns: usize, tiles: &[Vec<u8>]) {
    let [wide, high] = size.map(|n| n as usize);
    let rows = tiles.len().div_ceil(columns);
    let mut all = vec![0; wide * columns * high * rows * 4];
    for (i, tile) in tiles.iter().enumerate() {
        let (column, row) = (i % columns, i / columns);
        for (y, line) in tile.chunks_exact(wide * 4).enumerate() {
            let at = ((row * high + y) * wide * columns + column * wide) * 4;
            all[at..at + line.len()].copy_from_slice(line);
        }
    }
    let file = std::fs::File::create(path).expect("a file");
    let size = [wide * columns, high * rows].map(|n| n as u32);
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(&all).expect("a picture");
}

/// A texture to draw into that nobody looks at.
pub fn canvas(gpu: &Gpu, size: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

pub fn median(mut all: Vec<f32>) -> f32 {
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(0.0)
}
