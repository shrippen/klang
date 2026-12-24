//! The card: a Vulkan device of the engine's own, or one that somebody else made and keeps
//! (Qt for a window, later OpenXR for a headset). The only place with raw handles.
#![allow(unsafe_code)]

use ash::vk;
use wgpu::hal::api::Vulkan;
use wgpu::hal::vulkan as hal;

use crate::stage::FORMAT;

/// The device extensions wgpu takes as switched on wherever the card has them. Whoever makes
/// a device for `Gpu::adopt` asks for these; those the card lacks may be left out.
pub const EXTENSIONS: [&str; 8] = [
    "VK_KHR_swapchain_mutable_format",
    "VK_KHR_incremental_present",
    "VK_EXT_robustness2",
    "VK_KHR_external_memory_fd",
    "VK_EXT_external_memory_dma_buf",
    "VK_EXT_memory_budget",
    "VK_EXT_image_drm_format_modifier",
    "VK_GOOGLE_display_timing",
];

/// A Vulkan device somebody else made.
#[derive(Clone, Copy)]
pub struct Handles {
    pub instance: vk::Instance,
    /// The Vulkan version the instance was made for, as `vk::make_api_version`.
    pub api: u32,
    pub card: vk::PhysicalDevice,
    pub device: vk::Device,
    pub family: u32,
    pub queue: u32,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// E.g. "NVIDIA GeForce RTX 3090".
    pub name: String,
    /// E.g. "Mesa 26.3.3 (LLVM 23.1.7)".
    pub driver: String,
    /// Drawn by the processor: only the plainest quality is bearable.
    pub software: bool,
}

/// Timestamps where the card has them: they tell what a frame costs it. `more` is wanted
/// for measuring only.
fn describe(adapter: &wgpu::Adapter, more: wgpu::Features) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("stage"),
        required_features: adapter.features() & (wgpu::Features::TIMESTAMP_QUERY | more),
        // A layer for each picture (`pass/album.rs`); every card has far more than 256.
        required_limits: wgpu::Limits {
            max_texture_array_layers: adapter.limits().max_texture_array_layers,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Whether this machine has a card (or a driver in software) the engine can use.
pub fn present() -> bool {
    pollster::block_on(wgpu::Instance::default().request_adapter(&Default::default())).is_ok()
}

/// The card the engine would take for its own.
fn best(instance: &wgpu::Instance) -> Result<wgpu::Adapter, String> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| e.to_string())
}

/// Whether that card is a real one, not drawn by the processor. Opens no device.
pub fn real() -> bool {
    let kind = best(&wgpu::Instance::default()).map(|a| a.get_info().device_type);
    kind.is_ok_and(|kind| kind != wgpu::DeviceType::Cpu)
}

impl Gpu {
    fn new(adapter: &wgpu::Adapter, (device, queue): (wgpu::Device, wgpu::Queue)) -> Self {
        let info = adapter.get_info();
        // A mistake in one order costs that order, not the program.
        device.on_uncaptured_error(std::sync::Arc::new(|error| log::error!("stage: {error}")));
        log::info!("stage on {} {}", info.name, info.driver_info);
        Self {
            device,
            queue,
            software: info.device_type == wgpu::DeviceType::Cpu,
            name: info.name,
            driver: info.driver_info,
        }
    }

    /// A device of the engine's own: for pictures without a window.
    pub fn own() -> Result<Self, String> {
        Self::made(wgpu::Features::empty())
    }

    /// As `own`, able to count shader runs too (`Stage::meter`).
    pub fn own_metered() -> Result<Self, String> {
        Self::made(wgpu::Features::PIPELINE_STATISTICS_QUERY)
    }

    fn made(more: wgpu::Features) -> Result<Self, String> {
        let adapter = best(&wgpu::Instance::default())?;
        let made = pollster::block_on(adapter.request_device(&describe(&adapter, more)))
            .map_err(|e| e.to_string())?;
        Ok(Self::new(&adapter, made))
    }

    /// The engine on somebody else's device, who keeps owning it.
    ///
    /// wgpu judges by what the card can do, not by what the maker switched on. It believes in
    /// `robustBufferAccess2` and `robustImageAccess`, which Qt leaves off, and omits its own
    /// bounds checks for buffers and images. So every index in the engine's shaders is bounded
    /// by hand: loops of fixed length, `min` on what comes from data.
    ///
    /// # Safety
    /// The handles are live and outlive what is returned; everything drawn is submitted on
    /// the thread that also submits to that queue.
    pub unsafe fn adopt(from: &Handles) -> Result<Self, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        unsafe {
            let entry = ash::Entry::load().map_err(|e| text(&e))?;
            let raw = ash::Instance::load(entry.static_fn(), from.instance);
            // The empty callbacks tell wgpu not to destroy what it does not own.
            let instance = hal::Instance::from_raw(
                entry,
                raw.clone(),
                from.api,
                0,
                None,
                Vec::new(),
                wgpu::InstanceFlags::empty(),
                Default::default(),
                false,
                Default::default(),
                None,
                Some(Box::new(|| {})),
            )
            .map_err(|e| text(&e))?;
            let exposed = instance
                .expose_adapter(from.card)
                .ok_or("wgpu cannot use this card")?;
            let instance = wgpu::Instance::from_hal::<Vulkan>(instance);
            let wanted = exposed.features & wgpu::Features::TIMESTAMP_QUERY;
            let extensions = exposed.adapter.required_device_extensions(wanted);
            let adapter = instance.create_adapter_from_hal::<Vulkan>(exposed);

            let what = describe(&adapter, wgpu::Features::empty());
            let open = adapter
                .as_hal::<Vulkan>()
                .ok_or("no Vulkan adapter")?
                .device_from_raw(
                    ash::Device::load(raw.fp_v1_0(), from.device),
                    Some(Box::new(|| {})),
                    &extensions,
                    what.required_features,
                    &what.required_limits,
                    &what.memory_hints,
                    from.family,
                    from.queue,
                )
                .map_err(|e| text(&e))?;
            let made = adapter
                .create_device_from_hal::<Vulkan>(open, &what)
                .map_err(|e| text(&e))?;
            Ok(Self::new(&adapter, made))
        }
    }

    /// An image somebody else made and keeps, to draw into: a headset's swapchain has them,
    /// one of two layers (a `Shot` takes a view of one) or one an eye.
    ///
    /// # Safety
    /// `image` is a live 2D image of this device with one sample and one mip level, `size`
    /// large and `layers` deep, made as a colour attachment in `stage::FORMAT`, or in its
    /// sRGB twin with `MUTABLE_FORMAT` (the values drawn are sRGB already). It outlives the
    /// texture, and between two uses of the texture it is left in
    /// `COLOR_ATTACHMENT_OPTIMAL`, as OpenXR does.
    pub unsafe fn borrow(
        &self,
        image: vk::Image,
        size: [u32; 2],
        layers: u32,
    ) -> Option<wgpu::Texture> {
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: layers,
        };
        let raw = wgpu::hal::TextureDescriptor {
            label: Some("borrowed"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUses::COLOR_TARGET,
            memory_flags: wgpu::hal::MemoryFlags::empty(),
            view_formats: Vec::new(),
            texture_binding_view_dimension: None,
        };
        let ours = wgpu::TextureDescriptor {
            label: Some("borrowed"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        // SAFETY: what the caller says of the image is what both descriptions say; the empty
        // callback and `External` tell wgpu not to destroy or free it.
        unsafe {
            let texture = self.device.as_hal::<Vulkan>()?.texture_from_raw(
                image,
                &raw,
                Some(Box::new(|| {})),
                hal::TextureMemory::External,
            );
            Some(self.device.create_texture_from_hal::<Vulkan>(
                texture,
                &ours,
                wgpu::TextureUses::UNINITIALIZED,
                false,
            ))
        }
    }

    /// The Vulkan image behind `texture`, for whoever made the device to sample.
    pub fn image(texture: &wgpu::Texture) -> vk::Image {
        // SAFETY: only the handle is read; the caller keeps the texture alive.
        unsafe {
            texture
                .as_hal::<Vulkan>()
                .map_or(vk::Image::null(), |t| t.raw_handle())
        }
    }

    /// Waits until the card has done everything, the device's maker's work included.
    pub fn finish(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        // SAFETY: on the thread that submits to this device (see `adopt`).
        unsafe {
            if let Some(device) = self.device.as_hal::<Vulkan>() {
                let _ = device.raw_device().device_wait_idle();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::Quality;
    use crate::ride::Ride;
    use crate::scene::Scene;
    use crate::sound::Ear;
    use crate::stage::{Now, Shot, Stage};
    use crate::still::still;

    const SIZE: [u32; 2] = [96, 96];

    /// An image of two layers, as a headset's swapchain has them: made by somebody else (here
    /// by wgpu), known to the engine only as a Vulkan handle.
    fn swapchain(gpu: &Gpu) -> wgpu::Texture {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("swapchain"),
            size: wgpu::Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 2,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    fn read(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
        let row = SIZE[0] * 4;
        let row = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let out = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * SIZE[1] * 2),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: Some(SIZE[1]),
        };
        let to = wgpu::TexelCopyBufferInfo {
            buffer: &out,
            layout,
        };
        orders.copy_texture_to_buffer(texture.as_image_copy(), to, texture.size());
        gpu.queue.submit([orders.finish()]);
        out.map_async(wgpu::MapMode::Read, .., |_| {});
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let mapped = out.get_mapped_range(..).expect("mapped");
        mapped
            .chunks_exact(row as usize)
            .flat_map(|line| line[..SIZE[0] as usize * 4].to_vec())
            .collect()
    }

    #[test]
    fn both_eyes_go_into_the_layers_of_an_image_made_elsewhere() {
        let gpu = match Gpu::own() {
            Ok(gpu) => gpu,
            Err(why) => {
                assert!(std::env::var("KLANG_NO_VULKAN").is_ok(), "no Vulkan: {why}");
                return;
            }
        };
        let theirs = swapchain(&gpu);
        // Written once, so that wgpu does not clear it as new when it is read.
        gpu.queue.write_texture(
            theirs.as_image_copy(),
            &vec![0; (SIZE[0] * SIZE[1] * 8) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE[0] * 4),
                rows_per_image: Some(SIZE[1]),
            },
            theirs.size(),
        );
        gpu.queue.submit([]);

        // SAFETY: the image lives as long as `theirs` and is what the call asks for.
        let ours = unsafe { gpu.borrow(Gpu::image(&theirs), SIZE, 2) }.expect("wrapped");
        let layers = [0, 1].map(|layer| {
            ours.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });

        let mut ride = Ride::default();
        let setting = ride.step(1.0 / 60.0, &Ear::default().sound);
        let sound = Ear::default().sound;
        let now = Now {
            props: ride.props(),
            setting: &setting,
            sound: &sound,
            time: ride.time(),
        };
        let views = Ride::seat().pair(0.4);
        let mut stage = Stage::new(&gpu, &ride, Quality::PLAIN).expect("a stage");
        let shots = [0, 1].map(|i| Shot {
            view: views[i],
            target: &layers[i],
            size: SIZE,
        });
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        stage.draw(&gpu, &mut orders, &shots, &now);
        gpu.queue.submit([orders.finish()]);
        stage.sent(&gpu);
        gpu.finish();

        let wanted = still(&gpu, &mut stage, &views, SIZE, &now).expect("pictures");
        assert!(wanted[0] != wanted[1] && wanted[0].iter().any(|&v| v > 40));
        let seen = read(&gpu, &theirs);
        let (left, right) = seen.split_at(seen.len() / 2);
        assert!(left == wanted[0] && right == wanted[1]);
    }
}
