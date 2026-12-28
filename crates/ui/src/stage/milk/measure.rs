//! What a draw costs the card, for the measuring test (`times_at_4k`): each draw is noted,
//! with the card's own clock around it where `Mode::Times` asks. That waits for the card, so
//! `Mode::Pace` notes only when the draws came.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

use klang_buehne::gpu::Gpu;
use klang_buehne::wgpu;

const MARK_BYTES: u64 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Off = 0,
    Times = 1,
    Pace = 2,
}

pub(crate) struct Sample {
    /// The name of the preset shown.
    pub(crate) preset: String,
    pub(crate) at: Instant,
    /// 0 without `Mode::Times`.
    pub(crate) gpu_ms: f32,
}

pub(crate) static MODE: AtomicU8 = AtomicU8::new(Mode::Off as u8);
pub(crate) static SAMPLES: Mutex<Vec<Sample>> = Mutex::new(Vec::new());

fn mode() -> u8 {
    MODE.load(Ordering::Relaxed)
}

pub(super) struct Stopwatch {
    queries: wgpu::QuerySet,
    raw: wgpu::Buffer,
    out: wgpu::Buffer,
}

/// An empty pass that sets mark `index` once all before it is done.
fn mark(orders: &mut wgpu::CommandEncoder, queries: &wgpu::QuerySet, index: u32) {
    orders.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: None,
        timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
            query_set: queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(index),
        }),
    });
}

/// Before a draw.
pub(super) fn start(gpu: &Gpu) -> Option<Stopwatch> {
    if mode() != Mode::Times as u8 {
        return None;
    }
    assert!(
        gpu.device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY),
        "a card without a clock"
    );
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: MARK_BYTES,
            usage,
            mapped_at_creation: false,
        })
    };
    let watch = Stopwatch {
        queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        }),
        raw: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
        out: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
    };
    gpu.finish();
    let mut orders = gpu.device.create_command_encoder(&Default::default());
    mark(&mut orders, &watch.queries, 0);
    gpu.queue.submit([orders.finish()]);
    Some(watch)
}

/// After a draw; `preset` is the one shown, if any is yet.
pub(super) fn stop(gpu: &Gpu, watch: Option<Stopwatch>, preset: Option<&str>) {
    let Some(preset) = preset.filter(|_| mode() != Mode::Off as u8) else {
        return;
    };
    let gpu_ms = watch.map_or(0.0, |watch| read(gpu, &watch));
    SAMPLES.lock().unwrap().push(Sample {
        preset: preset.to_owned(),
        at: Instant::now(),
        gpu_ms,
    });
}

fn read(gpu: &Gpu, watch: &Stopwatch) -> f32 {
    let mut orders = gpu.device.create_command_encoder(&Default::default());
    mark(&mut orders, &watch.queries, 1);
    orders.resolve_query_set(&watch.queries, 0..2, &watch.raw, 0);
    orders.copy_buffer_to_buffer(&watch.raw, 0, &watch.out, 0, MARK_BYTES);
    gpu.queue.submit([orders.finish()]);
    watch.out.slice(..).map_async(wgpu::MapMode::Read, |done| {
        done.expect("the marks map");
    });
    gpu.finish();
    let mapped = watch.out.slice(..).get_mapped_range().expect("the marks");
    let (marks, _) = mapped.as_chunks::<8>();
    let ticks = u64::from_le_bytes(marks[1]).saturating_sub(u64::from_le_bytes(marks[0]));
    ticks as f32 * gpu.queue.get_timestamp_period() / 1e6
}
