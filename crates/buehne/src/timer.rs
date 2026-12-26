//! What a frame costs the card. Reads one frame at a time, later, without waiting.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::gpu::poll;

pub struct Timer {
    marks: wgpu::QuerySet,
    raw: wgpu::Buffer,
    out: wgpu::Buffer,
    tick_ns: f32,
    state: State,
    there: Arc<AtomicBool>,
}

#[derive(PartialEq)]
enum State {
    Free,
    Written,
    Asked,
}

const MARKS: u32 = 2;
const BYTES: u64 = 16;

impl Timer {
    /// None where the card has no clock to read.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("marks"),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            marks: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: MARKS,
            }),
            raw: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            out: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            tick_ns: queue.get_timestamp_period(),
            state: State::Free,
            there: Arc::default(),
        })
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
        if self.state == State::Free {
            self.mark(orders, 0);
        }
    }

    pub fn end(&mut self, orders: &mut wgpu::CommandEncoder) {
        if self.state != State::Free {
            return;
        }
        self.mark(orders, 1);
        orders.resolve_query_set(&self.marks, 0..MARKS, &self.raw, 0);
        orders.copy_buffer_to_buffer(&self.raw, 0, &self.out, 0, BYTES);
        self.state = State::Written;
    }

    /// After the frame was submitted. Milliseconds of an earlier frame once they are known.
    pub fn read(&mut self, device: &wgpu::Device) -> Option<f32> {
        if self.state == State::Written {
            let there = self.there.clone();
            self.out.map_async(wgpu::MapMode::Read, .., move |done| {
                there.store(done.is_ok(), Ordering::Release);
            });
            self.state = State::Asked;
        }
        let _ = poll(device, wgpu::PollType::Poll);
        if !self.there.swap(false, Ordering::Acquire) {
            return None;
        }

        let ticks = self.out.get_mapped_range(..).ok().map(|mapped| {
            let marks: &[u64] = bytemuck::cast_slice(&mapped);
            marks[1].saturating_sub(marks[0])
        });
        self.out.unmap();
        self.state = State::Free;
        ticks.map(|ticks| ticks as f32 * self.tick_ns / 1e6)
    }
}
