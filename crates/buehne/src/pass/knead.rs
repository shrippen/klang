//! The noise map of `shaders/knead.wgsl`: made on the card in the first frame that wants it.

use super::whole;

/// Voxels to each side of it.
const SIDE: u32 = 64;
const GROUP: u32 = 4;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Noise {
    pub view: wgpu::TextureView,
    /// Reads it: it goes round to all sides.
    pub wrap: wgpu::Sampler,
    /// Until it is made.
    knead: Option<(wgpu::ComputePipeline, wgpu::BindGroup)>,
}

impl Noise {
    /// `shader` is a module that holds `knead.wgsl`.
    pub fn new(device: &wgpu::Device, shader: &wgpu::ShaderModule) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("noise"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: SIDE,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = whole(&texture);

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("noise"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
                count: None,
            }],
        });
        let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("noise"),
            bind_group_layouts: &[None, None, Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("knead"),
            layout: Some(&lined),
            module: shader,
            entry_point: Some("knead"),
            compilation_options: Default::default(),
            cache: None,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("noise"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });

        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            view,
            wrap,
            knead: Some((pipeline, group)),
        }
    }

    /// Makes it, if it is not yet; group 2 is its own afterwards.
    pub fn make(&mut self, pass: &mut wgpu::ComputePass) {
        let Some((pipeline, group)) = self.knead.take() else {
            return;
        };
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(2, &group, &[]);
        pass.dispatch_workgroups(SIDE / GROUP, SIDE / GROUP, SIDE / GROUP);
    }
}
