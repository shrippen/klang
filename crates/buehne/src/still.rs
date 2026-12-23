//! A picture without a window: for tests and for looking at a scene while building it.

use crate::gpu::Gpu;
use crate::pass::whole;
use crate::stage::{FORMAT, Now, Shot, Stage};
use crate::view::View;

/// Draws `views` side by side in memory: straight RGBA each, `size` pixels.
pub fn still(
    gpu: &Gpu,
    stage: &mut Stage,
    views: &[View],
    size: [u32; 2],
    now: &Now,
) -> Result<Vec<Vec<u8>>, String> {
    taken(gpu, stage, views, size, now, None)
}

/// As `still`, while the stage changes scenes (`Stage::draw_changing`).
pub fn still_changing(
    gpu: &Gpu,
    stage: &mut Stage,
    views: &[View],
    size: [u32; 2],
    now: &Now,
    before: &Now,
) -> Result<Vec<Vec<u8>>, String> {
    taken(gpu, stage, views, size, now, Some(before))
}

fn taken(
    gpu: &Gpu,
    stage: &mut Stage,
    views: &[View],
    size: [u32; 2],
    now: &Now,
    before: Option<&Now>,
) -> Result<Vec<Vec<u8>>, String> {
    let extent = wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    };
    let row = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let targets: Vec<_> = views.iter().map(|_| target(gpu, extent, row)).collect();

    let mut orders = gpu.device.create_command_encoder(&Default::default());
    let shots: Vec<_> = views
        .iter()
        .zip(&targets)
        .map(|(view, (target, ..))| Shot {
            view: *view,
            target,
            size,
        })
        .collect();
    match before {
        Some(before) => stage.draw_changing(gpu, &mut orders, &shots, now, before),
        None => stage.draw(gpu, &mut orders, &shots, now),
    }
    for (_, texture, out) in &targets {
        orders.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: out,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
    }
    gpu.queue.submit([orders.finish()]);
    stage.sent(gpu);

    for (.., out) in &targets {
        out.map_async(wgpu::MapMode::Read, .., |_| {});
    }
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    targets
        .iter()
        .map(|(.., out)| {
            let mapped = out.get_mapped_range(..).map_err(|e| e.to_string())?;
            let width = size[0] as usize * 4;
            Ok(mapped
                .chunks_exact(row as usize)
                .flat_map(|line| line[..width].to_vec())
                .collect())
        })
        .collect()
}

/// A texture to draw into, and the buffer its picture is read back through.
fn target(
    gpu: &Gpu,
    size: wgpu::Extent3d,
    row: u32,
) -> (wgpu::TextureView, wgpu::Texture, wgpu::Buffer) {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("still"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let out = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("still"),
        size: u64::from(row * size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    (whole(&texture), texture, out)
}
