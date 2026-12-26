//! What a frame is made of and what it costs the card. Counting is a few additions a draw;
//! the card is only asked (timestamps, shader runs) after `Stage::meter`.
//!
//! ```text
//!  Stage::draw ─► Rec::pass ─┬─► Tally       always
//!                            └─► Meter       queries around the pass, if asked
//!  Stage::spent ◄── Probe    (after the frame was submitted; waits for it)
//! ```

use crate::gpu::poll;

/// Most passes a frame has: the swarms' steps, the clouds' light, five shadow maps and
/// twenty-three passes for each of two eyes (four of them mirrored pictures).
const MOST: u32 = 64;
/// Bytes of a timestamp pair, or of a pass's two shader counts.
const PAIR: u64 = 16;
const BYTES: u64 = MOST as u64 * PAIR;

/// The orders of one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub draws: u64,
    pub triangles: u64,
    /// Instances drawn: a mesh of ten places is ten.
    pub copies: u64,
    /// Particles of swarms stepped.
    pub grains: u64,
    /// Lamps the surfaces are lit by: each costs every pixel in its reach.
    pub lamps: u64,
}

impl Tally {
    pub(crate) fn draw(&mut self, triangles: u64, copies: u64) {
        self.draws += 1;
        self.triangles += triangles * copies;
        self.copies += copies;
    }
}

/// What a metered frame took.
#[derive(Clone, Debug, Default)]
pub struct Spent {
    pub tally: Tally,
    /// Runs of the vertex and the fragment shader; None where the card cannot count them.
    pub runs: Option<[u64; 2]>,
    /// Milliseconds of each pass as drawn, by name; empty without a clock.
    pub passes: Vec<(&'static str, f32)>,
    /// From the start of the first pass to the end of the last.
    pub card_ms: Option<f32>,
}

struct Meter {
    stamps: Option<wgpu::QuerySet>,
    runs: Option<wgpu::QuerySet>,
    /// Where each set of queries is resolved, and both copied to be read.
    raw: [wgpu::Buffer; 2],
    out: wgpu::Buffer,
    tick_ns: f32,
}

#[derive(Default)]
pub(crate) struct Probe {
    tally: Tally,
    names: Vec<&'static str>,
    meter: Option<Meter>,
}

/// Where a frame's passes are recorded.
pub(crate) struct Rec<'a> {
    pub orders: &'a mut wgpu::CommandEncoder,
    pub probe: &'a mut Probe,
}

impl Meter {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let has = |feature| device.features().contains(feature);
        let set = |ty, count| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("meter"),
                ty,
                count,
            })
        };
        let buffer = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("meter"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let raw = wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC;
        let counted = wgpu::PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
            | wgpu::PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS;
        Self {
            stamps: has(wgpu::Features::TIMESTAMP_QUERY)
                .then(|| set(wgpu::QueryType::Timestamp, 2 * MOST)),
            runs: has(wgpu::Features::PIPELINE_STATISTICS_QUERY)
                .then(|| set(wgpu::QueryType::PipelineStatistics(counted), MOST)),
            raw: [buffer(BYTES, raw), buffer(BYTES, raw)],
            out: buffer(
                2 * BYTES,
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            tick_ns: queue.get_timestamp_period(),
        }
    }
}

impl Probe {
    pub fn meter(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.meter = Some(Meter::new(device, queue));
    }

    /// A new frame begins, lit by `lamps`.
    pub fn start(&mut self, lamps: usize) {
        self.tally = Tally {
            lamps: lamps as u64,
            ..Default::default()
        };
        self.names.clear();
    }

    /// The frame's passes are recorded: has the answers written where they can be read.
    pub fn resolve(&self, orders: &mut wgpu::CommandEncoder) {
        let Some(meter) = &self.meter else { return };
        let passes = self.names.len() as u32;
        let sets = [(&meter.stamps, 2 * passes), (&meter.runs, passes)];
        for (i, (set, count)) in sets.into_iter().enumerate() {
            let Some(set) = set.as_ref().filter(|_| count > 0) else {
                continue;
            };
            orders.resolve_query_set(set, 0..count, &meter.raw[i], 0);
            orders.copy_buffer_to_buffer(&meter.raw[i], 0, &meter.out, i as u64 * BYTES, BYTES);
        }
    }

    /// What the last frame took. It must have been submitted; waits until it is done.
    pub fn spent(&self, device: &wgpu::Device) -> Spent {
        let mut spent = Spent {
            tally: self.tally,
            ..Default::default()
        };
        let Some(meter) = &self.meter else {
            return spent;
        };
        meter.out.map_async(wgpu::MapMode::Read, .., |_| {});
        if poll(device, wgpu::PollType::wait_indefinitely()).is_err() {
            return spent;
        }
        let Ok(mapped) = meter.out.get_mapped_range(..) else {
            return spent;
        };
        let words: &[u64] = bytemuck::cast_slice(&mapped);
        let (stamps, runs) = words.split_at(words.len() / 2);
        if meter.stamps.is_some() {
            let ms = |from: u64, to: u64| to.saturating_sub(from) as f32 * meter.tick_ns / 1e6;
            let pairs = stamps.as_chunks::<2>().0.iter().zip(&self.names);
            spent.passes = pairs.map(|(p, name)| (*name, ms(p[0], p[1]))).collect();
            let used = &stamps[..2 * self.names.len()];
            let first = used.iter().step_by(2).min();
            let last = used.iter().skip(1).step_by(2).max();
            spent.card_ms = first.zip(last).map(|(&a, &b)| ms(a, b));
        }
        if meter.runs.is_some() {
            let pairs = runs.as_chunks::<2>().0.iter().take(self.names.len());
            spent.runs = Some(pairs.fold([0, 0], |sum, p| [sum[0] + p[0], sum[1] + p[1]]));
        }
        drop(mapped);
        meter.out.unmap();
        spent
    }
}

impl Rec<'_> {
    /// One compute pass called `name`, run by `work`.
    pub fn compute(
        &mut self,
        name: &'static str,
        work: impl FnOnce(&mut wgpu::ComputePass, &mut Tally),
    ) {
        let index = self.probe.names.len() as u32;
        let metered = self.probe.meter.is_some() && index < MOST;
        if metered {
            self.probe.names.push(name);
        }
        let meter = self.probe.meter.as_ref().filter(|_| metered);
        let stamps = meter.and_then(|m| m.stamps.as_ref());
        let runs = meter.and_then(|m| m.runs.as_ref());

        let mut pass = self
            .orders
            .begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(name),
                timestamp_writes: stamps.map(|set| wgpu::ComputePassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: Some(2 * index),
                    end_of_pass_write_index: Some(2 * index + 1),
                }),
            });
        // Counts nothing here, but every query of the set that is read has been written.
        if let Some(set) = runs {
            pass.begin_pipeline_statistics_query(set, index);
        }
        work(&mut pass, &mut self.probe.tally);
        if runs.is_some() {
            pass.end_pipeline_statistics_query();
        }
    }

    /// One render pass called `name`, drawn by `work`.
    pub fn pass(
        &mut self,
        name: &'static str,
        what: wgpu::RenderPassDescriptor,
        work: impl FnOnce(&mut wgpu::RenderPass, &mut Tally),
    ) {
        let index = self.probe.names.len() as u32;
        let metered = self.probe.meter.is_some() && index < MOST;
        if metered {
            self.probe.names.push(name);
        }
        let meter = self.probe.meter.as_ref().filter(|_| metered);
        let stamps = meter.and_then(|m| m.stamps.as_ref());
        let runs = meter.and_then(|m| m.runs.as_ref());
        // Built anew: the borrow of the query set is shorter than the caller's.
        let what = wgpu::RenderPassDescriptor {
            label: Some(name),
            timestamp_writes: stamps.map(|set| wgpu::RenderPassTimestampWrites {
                query_set: set,
                beginning_of_pass_write_index: Some(2 * index),
                end_of_pass_write_index: Some(2 * index + 1),
            }),
            ..what
        };

        let mut pass = self.orders.begin_render_pass(&what);
        if let Some(set) = runs {
            pass.begin_pipeline_statistics_query(set, index);
        }
        work(&mut pass, &mut self.probe.tally);
        if runs.is_some() {
            pass.end_pipeline_statistics_query();
        }
    }
}
