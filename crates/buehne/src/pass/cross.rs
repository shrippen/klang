//! A change of scenes, on the card: what is left of the old picture is kept as linear light,
//! one texture an eye, and mixed with the new scene's before development.
//!
//! ```text
//!  eye's textures (drawn, corners, glow) ─┬─ keep  ──► left (linear)
//!                  left ──────────────┴─ cross ──► target (developed)
//! ```

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};

use super::after::{Trail, covering, full};
use super::shade::{self, Shade};
use super::store::{self, SMOOTH, Store};
use super::{LIGHT, sheet, whole};
use crate::meter::Rec;

/// The parts of the two pictures in what is seen; what is missing to 1 is `through`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shares {
    pub old: f32,
    pub new: f32,
    pub through: Vec3,
}

impl Shares {
    /// Only what the eye's textures hold.
    pub const NEW: Self = Self {
        old: 0.0,
        new: 1.0,
        through: Vec3::ZERO,
    };
    pub const OLD: Self = Self {
        old: 1.0,
        new: 0.0,
        through: Vec3::ZERO,
    };
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Raw {
    share: Vec4,
    through: Vec4,
}

pub struct Cross {
    layout: wgpu::BindGroupLayout,
    keep: wgpu::RenderPipeline,
    cross: wgpu::RenderPipeline,
    shares: wgpu::Buffer,
    none: wgpu::TextureView,
}

/// The old picture of one eye, as large as what it is developed into: scaled up it would
/// show other edges than before.
pub struct Left {
    size: [u32; 2],
    view: wgpu::TextureView,
}

impl Left {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let view = whole(&sheet(device, size, LIGHT, 1, 1));
        Self { size, view }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }
}

impl Cross {
    pub fn new(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        target: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        let two = wgpu::TextureViewDimension::D2;
        let [drawn, corners, glow, fars, left] =
            [0, 1, 2, 3, 4].map(|i| store::texture(i, SMOOTH, two));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cross"),
            entries: &[drawn, corners, glow, fars, left, store::uniform(5)],
        });
        let kit = super::airlight::kit();
        let parts = [
            include_str!("../../shaders/kernel.wgsl"),
            &kit,
            include_str!("../../shaders/after.wgsl"),
            include_str!("../../shaders/cross.wgsl"),
        ];
        let shader = super::shader(device, "cross", &parts)?;
        let lined = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cross"),
            bind_group_layouts: &[Some(frame), Some(&shade::layout(device)), Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry, format| covering(device, &lined, &shader, entry, format, None);
        Ok(Self {
            keep: make("keep", LIGHT),
            cross: make("cross_", target),
            shares: store::buffer(device, size_of::<Raw>()),
            none: whole(&sheet(device, [1, 1], LIGHT, 1, 1)),
            layout,
        })
    }

    /// How the next orders mix; holds for all passes of one submit.
    pub fn share(&self, queue: &wgpu::Queue, shares: Shares) {
        let raw = Raw {
            share: Vec4::new(shares.old, shares.new, 0.0, 0.0),
            through: shares.through.extend(0.0),
        };
        queue.write_buffer(&self.shares, 0, bytemuck::bytes_of(&raw));
    }

    fn group(&self, device: &wgpu::Device, trail: &Trail, left: Option<&Left>) -> wgpu::BindGroup {
        let [drawn, corners, glow, fars] = trail.parts();
        let left = left.map_or(&self.none, |left| &left.view);
        let [a, b, c, d, e] =
            [drawn, corners, glow, fars, left].map(wgpu::BindingResource::TextureView);
        store::group(
            device,
            &self.layout,
            [a, b, c, d, e, self.shares.as_entire_binding()],
        )
    }

    /// Records what is seen of `trail` over `old` into `to`, as light.
    pub fn keep(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        [frame, shade]: [&wgpu::BindGroup; 2],
        trail: &Trail,
        old: Option<&Left>,
        to: &Left,
    ) {
        let from = self.group(device, trail, old);
        full(rec, "keep", &self.keep, [frame, shade, &from], &to.view);
    }

    /// Records the developed mix of `trail` and `old` into `target`.
    pub fn develop(
        &self,
        device: &wgpu::Device,
        rec: &mut Rec,
        [frame, shade]: [&wgpu::BindGroup; 2],
        trail: &Trail,
        old: Option<&Left>,
        target: &wgpu::TextureView,
    ) {
        let from = self.group(device, trail, old);
        full(rec, "cross", &self.cross, [frame, shade, &from], target);
    }

    /// The groups every pass reads first: the eye's numbers and the shadow maps.
    pub fn groups<'a>(store: &'a Store, shade: &'a Shade, eye: usize) -> [&'a wgpu::BindGroup; 2] {
        [&store.groups[eye], &shade.group]
    }
}
