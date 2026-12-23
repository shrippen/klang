//! A group that is a model, on the card: its mesh, and its things' bones in their poses.
//!
//! ```text
//!  bones: [bones a thing | 3 rows × bones of thing 0 | of thing 1 | …]   (`shaders/model.wgsl`)
//! ```
//!
//! The bones of a whole group are worked out again when anything of it changed; a still
//! model has none and costs nothing.

use glam::Vec4;
use wgpu::util::DeviceExt;

use super::batches::Load;
use super::store::group as bind;
use crate::model::{Room, Sides};
use crate::props::{self, Group};

/// Rows a bone's matrix takes.
const ROWS: usize = 3;

pub struct Figure {
    pub corners: wgpu::Buffer,
    pub order: wgpu::Buffer,
    bones: wgpu::Buffer,
    /// Group 2 of the passes that draw models.
    pub group: wgpu::BindGroup,
    pub indices: u32,
    pub sides: Sides,
    /// Things that fit the card's buffer at most.
    pub most: u32,
    /// Kept, so a settled scene asks for no memory.
    rows: Vec<Vec4>,
    room: Room,
}

/// The layout of `Figure::group`; every one made is the same.
pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bones"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

const BONES: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);

fn filled(device: &wgpu::Device, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("model"),
        contents: bytes,
        usage,
    })
}

impl Figure {
    pub fn new(device: &wgpu::Device, figure: &props::Figure) -> Self {
        let model = &figure.model;
        let limits = device.limits();
        let bytes = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let each = model.bones() * ROWS * size_of::<Vec4>();
        let most = match each {
            0 => u64::from(u32::MAX),
            _ => (bytes / 2) / each as u64,
        };
        let most = most.min(u64::from(u32::MAX)) as u32;
        let (mut rows, mut room) = (Vec::new(), Room::default());
        posed(figure, most, &mut room, &mut rows);
        let bones = filled(device, bytemuck::cast_slice(&rows), BONES);
        let group = bind(device, &layout(device), [bones.as_entire_binding()]);
        Self {
            corners: filled(
                device,
                bytemuck::cast_slice(model.vertices()),
                wgpu::BufferUsages::VERTEX,
            ),
            order: filled(
                device,
                bytemuck::cast_slice(model.order()),
                wgpu::BufferUsages::INDEX,
            ),
            bones,
            group,
            indices: model.order().len() as u32,
            sides: model.sides(),
            most,
            rows,
            room,
        }
    }

    /// Takes the things' poses to the card.
    fn pose(&mut self, device: &wgpu::Device, figure: &props::Figure, load: &mut Load) {
        posed(figure, self.most, &mut self.room, &mut self.rows);
        let bytes: &[u8] = bytemuck::cast_slice(&self.rows);
        if bytes.len() as u64 <= self.bones.size() {
            load.push(&self.bones, 0, bytes);
            return;
        }
        let size = (bytes.len() as u64).next_power_of_two();
        self.bones = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bones"),
            size,
            usage: BONES,
            mapped_at_creation: false,
        });
        self.group = bind(device, &layout(device), [self.bones.as_entire_binding()]);
        load.push(&self.bones, 0, bytes);
    }

    /// Takes what changed in `group` after the stamp `seen`.
    pub fn follow(&mut self, device: &wgpu::Device, group: &Group, seen: u64, load: &mut Load) {
        if let Some(figure) = group.figure()
            && group.changed() > seen
        {
            self.pose(device, figure, load);
        }
    }
}

/// The head row and the bones of the first `most` things.
fn posed(figure: &props::Figure, most: u32, room: &mut Room, rows: &mut Vec<Vec4>) {
    let model = &figure.model;
    rows.clear();
    rows.push(Vec4::new(model.bones() as f32, 0.0, 0.0, 0.0));
    if model.bones() > 0 {
        for pose in figure.poses.iter().take(most as usize) {
            model.write_pose(pose, room, rows);
        }
    }
    // The shader reaches three rows back from the end.
    rows.resize(rows.len().max(4), Vec4::ZERO);
}
