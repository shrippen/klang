//! The texture a picture is drawn into and Qt shows, with those of old sizes that Qt may
//! still be reading.

use klang_buehne::gpu::Gpu;
use klang_buehne::stage::FORMAT;
use klang_buehne::vk::Handle;
use klang_buehne::wgpu;

/// So many frames a texture outlives its last use: Qt has up to three on their way, and
/// wgpu does not know of them.
const OUTLIVES: u32 = 4;

pub(super) struct Picked {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    pub(super) size: [u32; 2],
}

#[derive(Default)]
pub(super) struct Target {
    current: Option<Picked>,
    /// Textures of an old size, each with the frames it still has to live.
    old: Vec<(wgpu::Texture, u32)>,
}

impl Target {
    pub(super) fn current(&self) -> Option<&Picked> {
        self.current.as_ref()
    }

    /// The one of the size before, while it lives.
    pub(super) fn before(&self) -> Option<&wgpu::Texture> {
        self.old.last().map(|(texture, _)| texture)
    }

    /// A target of `size`; true when it is new and so still empty.
    pub(super) fn fit(&mut self, device: &wgpu::Device, size: [u32; 2]) -> bool {
        if self.current.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("stage"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let new = Picked {
            texture,
            view,
            size,
        };
        let old = self.current.replace(new);
        self.old.extend(old.map(|old| (old.texture, OUTLIVES)));
        true
    }

    /// Readies the picture drawn for Qt's shaders; Qt submits to the same queue afterwards.
    pub(super) fn hand(&self, orders: &mut wgpu::CommandEncoder) {
        let Some(picked) = &self.current else {
            return;
        };
        orders.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::TextureTransition {
                texture: &picked.texture,
                selector: None,
                state: wgpu::TextureUses::RESOURCE,
            }),
        );
    }

    /// The Vulkan image Qt shows; 0: none.
    pub(super) fn image(&self) -> u64 {
        let image = self.current.as_ref().map(|t| Gpu::image(&t.texture));
        image.map_or(0, Handle::as_raw)
    }

    /// A frame has gone by.
    pub(super) fn age(&mut self) {
        self.old.retain_mut(|(_, frames)| {
            *frames -= 1;
            *frames > 0
        });
    }

    pub(super) fn clear(&mut self) {
        self.current = None;
        self.old.clear();
    }
}
