//! The texture the picture ends in, the way out of it, the card's stopwatch, and the
//! simplest thing to draw: a triangle.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ash::vk;
use wgpu::hal::api::Vulkan;

use crate::link::{Handles, Link};
use crate::measure::{self, Part};

/// Qt takes a foreign Vulkan image as this format; the shaders write sRGB values themselves.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const PIXEL: u32 = 4;

pub struct Target {
    pub size: (u32, u32),
    pub view: wgpu::TextureView,
    pub link: Option<Link>,
    texture: wgpu::Texture,
    out: wgpu::Buffer,
    row: u32,
}

impl Target {
    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let texture = device.create_texture(&Self::picture(size));
        Self::with(device, size, texture)
    }

    /// In memory shared with OpenGL.
    pub fn linked(device: &wgpu::Device, size: (u32, u32)) -> (Self, Handles) {
        let (texture, link, handles) = Link::new(device, &Self::picture(size));
        let mut target = Self::with(device, size, texture);
        target.link = Some(link);
        (target, handles)
    }

    fn picture(size: (u32, u32)) -> wgpu::TextureDescriptor<'static> {
        wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        }
    }

    fn with(device: &wgpu::Device, size: (u32, u32), texture: wgpu::Texture) -> Self {
        let row = (size.0 * PIXEL).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("way out"),
            size: u64::from(row) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            size,
            view: texture.create_view(&Default::default()),
            link: None,
            texture,
            out,
            row,
        }
    }

    /// The last order of a shared or linked frame: the image becomes readable for Qt's
    /// shaders. Shared, Qt submits to the same queue afterwards and this barrier is all the
    /// waiting needed; linked, the semaphores do the waiting.
    pub fn hand_over(&self, orders: &mut wgpu::CommandEncoder) {
        orders.transition_resources(
            std::iter::empty(),
            std::iter::once(wgpu::TextureTransition {
                texture: &self.texture,
                selector: None,
                state: wgpu::TextureUses::RESOURCE,
            }),
        );
    }

    pub fn image(&self) -> vk::Image {
        // SAFETY: only the handle is read; `self` keeps the image alive.
        unsafe {
            self.texture
                .as_hal::<Vulkan>()
                .expect("a Vulkan texture")
                .raw_handle()
        }
    }

    /// Submits, waits for the card and copies the picture into `pixels`.
    pub fn fetch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut orders: wgpu::CommandEncoder,
        pixels: &mut [u8],
    ) {
        orders.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.out,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.row),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        queue.submit([orders.finish()]);
        self.out.map_async(wgpu::MapMode::Read, .., |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the card answers");

        let width = (self.size.0 * PIXEL) as usize;
        let mapped = self.out.get_mapped_range(..).expect("mapped above");
        for (to, from) in pixels
            .chunks_exact_mut(width)
            .zip(mapped.chunks_exact(self.row as usize))
        {
            to.copy_from_slice(&from[..width]);
        }
        drop(mapped);
        self.out.unmap();
    }
}

/// The card's time between two marks. Reads one frame at a time, later, without waiting.
pub struct Timer {
    marks: wgpu::QuerySet,
    raw: wgpu::Buffer,
    out: wgpu::Buffer,
    tick_ns: f64,
    state: Waiting,
    there: Arc<AtomicBool>,
}

#[derive(PartialEq)]
enum Waiting {
    Free,
    Written,
    Asked,
}

const MARKS: u32 = 2;
const MARKS_BYTES: u64 = 16;

impl Timer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("marks"),
                size: MARKS_BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            marks: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: MARKS,
            }),
            raw: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            out: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            tick_ns: f64::from(queue.get_timestamp_period()),
            state: Waiting::Free,
            there: Arc::default(),
        }
    }

    /// An empty pass that only sets a mark: needs no feature beyond timestamps in passes.
    fn mark(&self, orders: &mut wgpu::CommandEncoder, index: u32) {
        orders.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.marks,
                beginning_of_pass_write_index: None,
                end_of_pass_write_index: Some(index),
            }),
        });
    }

    pub fn begin(&self, orders: &mut wgpu::CommandEncoder) {
        if self.state == Waiting::Free {
            self.mark(orders, 0);
        }
    }

    pub fn end(&mut self, orders: &mut wgpu::CommandEncoder) {
        if self.state != Waiting::Free {
            return;
        }
        self.mark(orders, 1);
        orders.resolve_query_set(&self.marks, 0..MARKS, &self.raw, 0);
        orders.copy_buffer_to_buffer(&self.raw, 0, &self.out, 0, MARKS_BYTES);
        self.state = Waiting::Written;
    }

    pub fn read(&mut self, device: &wgpu::Device) {
        if self.state == Waiting::Written {
            let there = self.there.clone();
            self.out.map_async(wgpu::MapMode::Read, .., move |_| {
                there.store(true, Ordering::Release)
            });
            self.state = Waiting::Asked;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        if !self.there.swap(false, Ordering::Acquire) {
            return;
        }

        let mapped = self.out.get_mapped_range(..).expect("mapped above");
        let marks: &[u64] = bytemuck::cast_slice(&mapped);
        let ticks = marks[1].saturating_sub(marks[0]);
        measure::add(Part::Card, ticks as f64 * self.tick_ns / 1e6);
        drop(mapped);
        self.out.unmap();
        self.state = Waiting::Free;
    }
}

pub struct Triangle {
    pipeline: wgpu::RenderPipeline,
}

impl Triangle {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("triangle.wgsl"));
        Self {
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("triangle"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("colour"),
                    compilation_options: Default::default(),
                    targets: &[Some(FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            }),
        }
    }

    pub fn draw(&self, orders: &mut wgpu::CommandEncoder, target: &Target) {
        let mut pass = orders.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("triangle"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}
