//! The squares of ground drawn in a frame, each an instance of one grid.

use crate::land::NODE;

/// Indices of a node's grid.
pub const GRID: u32 = NODE * NODE * 6;

/// The nodes of ground of one list.
pub struct Nodes {
    pub buffer: wgpu::Buffer,
    pub count: u32,
}

/// The indices of a node's 17 by 17 corners, every square cut from (0, 0) to (1, 1).
pub fn grid() -> Vec<u32> {
    let row = NODE + 1;
    let squares = (0..NODE * NODE).map(|i| i / NODE * row + i % NODE);
    squares
        .flat_map(|a| [a, a + row, a + row + 1, a, a + row + 1, a + 1])
        .collect()
}

fn empty_nodes(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("land nodes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Nodes {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: empty_nodes(device, 4096),
            count: 0,
        }
    }

    pub fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, nodes: &[[f32; 4]]) {
        let bytes: &[u8] = bytemuck::cast_slice(nodes);
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = empty_nodes(device, (bytes.len() as u64).next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        self.count = nodes.len() as u32;
    }
}
