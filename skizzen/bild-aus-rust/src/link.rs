//! The linked way: the picture lies in memory that Vulkan and OpenGL both know, and two
//! semaphores pass it to and fro on the card. The CPU neither copies nor waits.
//!
//! ```text
//!  wgpu (Vulkan) draws ──drawn──► Qt (OpenGL) samples ──read──► wgpu draws the next
//! ```

use ash::{khr, vk};
use wgpu::hal::api::Vulkan;
use wgpu::hal::vulkan as hal;

/// What OpenGL takes over: file descriptors, each owned by whoever imports it. The same
/// layout as `Link` in `pane.cpp`.
#[repr(C)]
#[derive(Default)]
pub struct Handles {
    pub memory: i32,
    pub drawn: i32,
    pub read: i32,
    pub bytes: u64,
}

const MEMORY: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD;
const SEMAPHORE: vk::ExternalSemaphoreHandleTypeFlags =
    vk::ExternalSemaphoreHandleTypeFlags::OPAQUE_FD;

/// The two semaphores of one texture.
pub struct Link {
    device: ash::Device,
    drawn: vk::Semaphore,
    read: vk::Semaphore,
    /// OpenGL had the picture before: its reading is waited for.
    used: bool,
}

/// wgpu on a device of its own that can share semaphores too; memory it can already.
pub fn open() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a card with Vulkan");
    let what = crate::painter::describe(&adapter);
    // SAFETY: the callback only adds an extension the card has, or opening fails.
    let (device, queue) = unsafe {
        let open = adapter
            .as_hal::<Vulkan>()
            .expect("a Vulkan adapter")
            .open_with_callback(
                what.required_features,
                &what.required_limits,
                &what.memory_hints,
                Some(Box::new(|args| {
                    args.extensions.push(khr::external_semaphore_fd::NAME)
                })),
            )
            .expect("a device that shares semaphores");
        adapter
            .create_device_from_hal::<Vulkan>(open, &what)
            .expect("wgpu takes the device")
    };
    (adapter, device, queue)
}

impl Link {
    /// A texture as `what` says in shared memory, its semaphores, and the handles for OpenGL.
    pub fn new(
        device: &wgpu::Device,
        what: &wgpu::TextureDescriptor<'_>,
    ) -> (wgpu::Texture, Self, Handles) {
        // SAFETY: every handle is made here from the live device; wgpu owns image and memory
        // afterwards, `Link` the semaphores.
        unsafe {
            let open = device.as_hal::<Vulkan>().expect("a Vulkan device");
            let raw = open.raw_device().clone();
            let instance = open.shared_instance().raw_instance();
            let (image, memory, bytes) = image(&raw, instance, open.raw_physical_device(), what);

            let files = khr::external_memory_fd::Device::new(instance, &raw);
            let ask = vk::MemoryGetFdInfoKHR::default()
                .memory(memory)
                .handle_type(MEMORY);
            let memory_fd = files.get_memory_fd(&ask).expect("the memory's file");
            let gates = khr::external_semaphore_fd::Device::new(instance, &raw);
            let (drawn, drawn_fd) = semaphore(&raw, &gates);
            let (read, read_fd) = semaphore(&raw, &gates);

            let made = open.texture_from_raw(
                image,
                &wgpu::hal::TextureDescriptor {
                    label: what.label,
                    size: what.size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: what.dimension,
                    format: what.format,
                    usage: wgpu::TextureUses::COLOR_TARGET
                        | wgpu::TextureUses::RESOURCE
                        | wgpu::TextureUses::COPY_SRC,
                    memory_flags: wgpu::hal::MemoryFlags::empty(),
                    view_formats: Vec::new(),
                    texture_binding_view_dimension: None,
                },
                None,
                hal::TextureMemory::Dedicated(memory),
            );
            drop(open);
            let texture = device.create_texture_from_hal::<Vulkan>(
                made,
                what,
                wgpu::TextureUses::UNINITIALIZED,
                false,
            );
            let link = Self {
                device: raw,
                drawn,
                read,
                used: false,
            };
            let handles = Handles {
                memory: memory_fd,
                drawn: drawn_fd,
                read: read_fd,
                bytes,
            };
            (texture, link, handles)
        }
    }

    /// Before the frame's submit: it waits for OpenGL's reading and tells when it is drawn.
    pub fn join(&mut self, queue: &wgpu::Queue) {
        // SAFETY: the semaphores live as long as the texture; the next submit takes them.
        unsafe {
            let queue = queue.as_hal::<Vulkan>().expect("a Vulkan queue");
            if std::mem::replace(&mut self.used, true) {
                let stage = vk::PipelineStageFlags::ALL_COMMANDS;
                queue.add_wait_semaphore(self.read, None, stage);
            }
            queue.add_signal_semaphore(self.drawn, None);
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // SAFETY: the painter keeps an old target for a few frames. It does not ask the card
        // whether it is done: enough for the trial, not for the engine.
        unsafe {
            self.device.destroy_semaphore(self.drawn, None);
            self.device.destroy_semaphore(self.read, None);
        }
    }
}

unsafe fn image(
    raw: &ash::Device,
    instance: &ash::Instance,
    card: vk::PhysicalDevice,
    what: &wgpu::TextureDescriptor<'_>,
) -> (vk::Image, vk::DeviceMemory, u64) {
    let mut outside = vk::ExternalMemoryImageCreateInfo::default().handle_types(MEMORY);
    let info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_UNORM)
        .extent(vk::Extent3D {
            width: what.size.width,
            height: what.size.height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC,
        )
        .push_next(&mut outside);
    unsafe {
        let image = raw.create_image(&info, None).expect("an image to share");
        let needs = raw.get_image_memory_requirements(image);
        let kinds = instance.get_physical_device_memory_properties(card);
        let kind = kinds
            .memory_types_as_slice()
            .iter()
            .enumerate()
            .position(|(at, kind)| {
                needs.memory_type_bits & (1 << at) != 0
                    && kind
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .expect("memory on the card");

        let mut alone = vk::MemoryDedicatedAllocateInfo::default().image(image);
        let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(MEMORY);
        let ask = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(kind as u32)
            .push_next(&mut alone)
            .push_next(&mut export);
        let memory = raw.allocate_memory(&ask, None).expect("memory to share");
        raw.bind_image_memory(image, memory, 0).expect("bound");
        (image, memory, needs.size)
    }
}

unsafe fn semaphore(
    raw: &ash::Device,
    gates: &khr::external_semaphore_fd::Device,
) -> (vk::Semaphore, i32) {
    let mut export = vk::ExportSemaphoreCreateInfo::default().handle_types(SEMAPHORE);
    unsafe {
        let made = raw
            .create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(&mut export),
                None,
            )
            .expect("a semaphore to share");
        let ask = vk::SemaphoreGetFdInfoKHR::default()
            .semaphore(made)
            .handle_type(SEMAPHORE);
        (made, gates.get_semaphore_fd(&ask).expect("its file"))
    }
}
