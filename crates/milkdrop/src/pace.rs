//! What a frame costs the card, and how small to draw when that is too much.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Timed frames judged at once: a second at 60 Hz.
const FRAMES: usize = 60;
/// The most a frame should cost the card: 16.7 ms at 60 Hz, less what else is drawn.
const SLOW_MS: f32 = 10.0;
/// Each step draws this much of the size before, down to the smallest.
const STEP: f32 = 0.75;
const SMALLEST: f32 = 0.5;

/// The rule: half the frames of a second slower than `SLOW_MS` shrink the picture by a step.
/// E.g. 14 ms at full size: draw at 0.75, so about half the pixels.
pub(crate) struct Pace {
    times: Vec<f32>,
    scale: f32,
}

impl Pace {
    pub(crate) fn new() -> Pace {
        Pace {
            times: Vec::with_capacity(FRAMES),
            scale: 1.0,
        }
    }

    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    /// Takes a frame's time; the new scale when it is to change.
    pub(crate) fn push(&mut self, ms: f32) -> Option<f32> {
        self.times.push(ms);
        if self.times.len() < FRAMES {
            return None;
        }
        self.times.sort_by(f32::total_cmp);
        let median = self.times[FRAMES / 2];
        self.times.clear();
        if median <= SLOW_MS || self.scale <= SMALLEST {
            return None;
        }
        self.scale = (self.scale * STEP).max(SMALLEST);
        Some(self.scale)
    }

    /// A new preset starts at full size.
    pub(crate) fn reset(&mut self) {
        *self = Pace::new();
    }
}

#[derive(PartialEq)]
enum Marks {
    Free,
    Written,
    Asked,
}

const MARK_BYTES: u64 = 16;

/// Times one frame at a time by the card's clock, later, without waiting.
pub(crate) struct Timer {
    queries: wgpu::QuerySet,
    raw: wgpu::Buffer,
    out: wgpu::Buffer,
    tick_ns: f32,
    marks: Marks,
    there: Arc<AtomicBool>,
}

impl Timer {
    /// None where the card has no clock to read: nothing is ever scaled there.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Timer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("milkdrop marks"),
                size: MARK_BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Timer {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            raw: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            out: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            tick_ns: queue.get_timestamp_period(),
            marks: Marks::Free,
            there: Arc::default(),
        })
    }

    /// An empty pass that only sets a mark: needs no feature beyond timestamps in passes.
    fn mark(&self, encoder: &mut wgpu::CommandEncoder, index: u32) {
        encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: None,
                end_of_pass_write_index: Some(index),
            }),
        });
    }

    pub(crate) fn begin(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.marks == Marks::Free {
            self.mark(encoder, 0);
        }
    }

    pub(crate) fn end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.marks != Marks::Free {
            return;
        }
        self.mark(encoder, 1);
        encoder.resolve_query_set(&self.queries, 0..2, &self.raw, 0);
        encoder.copy_buffer_to_buffer(&self.raw, 0, &self.out, 0, MARK_BYTES);
        self.marks = Marks::Written;
    }

    /// After the frame was submitted. Milliseconds of an earlier frame once they are known.
    pub(crate) fn read(&mut self, device: &wgpu::Device) -> Option<f32> {
        if self.marks == Marks::Written {
            let there = self.there.clone();
            self.out
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |done| {
                    there.store(done.is_ok(), Ordering::Release);
                });
            self.marks = Marks::Asked;
        }
        if let Err(why) = device.poll(wgpu::PollType::Poll) {
            log::warn!("milkdrop: {why}");
        }
        if !self.there.swap(false, Ordering::Acquire) {
            return None;
        }

        let ticks = self.out.slice(..).get_mapped_range().ok().map(|mapped| {
            let (marks, _) = mapped.as_chunks::<8>();
            let [begin, end] = [marks[0], marks[1]].map(u64::from_le_bytes);
            end.saturating_sub(begin)
        });
        self.out.unmap();
        self.marks = Marks::Free;
        ticks.map(|ticks| ticks as f32 * self.tick_ns / 1e6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pace: &mut Pace, ms: f32, frames: usize) -> Vec<f32> {
        (0..frames).filter_map(|_| pace.push(ms)).collect()
    }

    #[test]
    fn slow_for_good_shrinks_step_by_step() {
        let mut pace = Pace::new();
        assert_eq!(run(&mut pace, 14.0, 4 * FRAMES), [0.75, 0.5625, 0.5]);
        pace.reset();
        assert_eq!(pace.scale(), 1.0);
    }

    #[test]
    fn single_slow_frames_do_not_count() {
        let mut pace = Pace::new();
        assert!(run(&mut pace, 4.0, FRAMES / 2 + 1).is_empty());
        assert!(run(&mut pace, 90.0, FRAMES / 2 - 1).is_empty());
    }
}
