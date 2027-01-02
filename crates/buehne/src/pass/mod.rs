//! The steps from a scene to a picture, one file each. All share the bindings of `store.rs`.

pub mod after;
pub mod airlight;
mod album;
mod batches;
mod cloud;
pub mod cross;
mod figures;
mod flock;
mod knead;
pub mod land;
pub mod mask;
pub mod painter;
mod places;
pub mod shade;
mod sift;
pub mod store;
mod water;

/// Light is added up in this; alpha holds the distance to the eye.
pub const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A texture to draw into and read from.
pub fn sheet(
    device: &wgpu::Device,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    samples: u32,
    levels: u32,
) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    // The depth is read back by swarms of light (`flock.rs`), however many samples it has.
    if samples == 1 || format == DEPTH {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    // A scene with water keeps a copy of it (`painter.rs`).
    if samples == 1 && format == LIGHT {
        usage |= wgpu::TextureUsages::COPY_SRC;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("stage"),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// A buffer called `label` of just these bytes. wgpu's `create_buffer_init` panics where the
/// card is lost; here the buffer stays empty.
pub fn filled(
    device: &wgpu::Device,
    label: &str,
    bytes: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (bytes.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT),
        usage,
        mapped_at_creation: !bytes.is_empty(),
    });
    if bytes.is_empty() {
        return buffer;
    }
    if let Ok(mut to) = buffer.get_mapped_range_mut(..) {
        to.slice(..bytes.len()).copy_from_slice(bytes);
    }
    buffer.unmap();
    buffer
}

pub fn whole(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&Default::default())
}

pub fn colour<'a>(
    view: &'a wgpu::TextureView,
    into: Option<&'a wgpu::TextureView>,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'a> {
    let store = if into.is_some() {
        wgpu::StoreOp::Discard
    } else {
        wgpu::StoreOp::Store
    };
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: into,
        ops: wgpu::Operations { load, store },
    }
}

/// The shader of `parts`, or what is wrong with it.
pub fn shader(
    device: &wgpu::Device,
    label: &str,
    parts: &[&str],
) -> Result<wgpu::ShaderModule, String> {
    let code = parts.join("\n");
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(code.as_str().into()),
    });
    let Some(error) = pollster::block_on(scope.pop()) else {
        return Ok(module);
    };

    let told = pollster::block_on(module.get_compilation_info()).messages;
    let lines: Vec<String> = told.into_iter().map(|message| message.message).collect();
    Err(if lines.is_empty() {
        error.to_string()
    } else {
        lines.join("\n")
    })
}
