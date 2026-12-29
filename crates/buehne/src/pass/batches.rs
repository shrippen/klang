//! The scene's things on the card, a batch for each group. Only what changed since the last
//! frame goes there.
//!
//! ```text
//!  Props ──changed runs──► `bytes` ──one write──► staging ──copies in `orders`──► buffers
//! ```
//!
//! One write however many runs, and the copies lie in the frame's own orders: its shadow maps
//! see them, and two draws before one submit do not overwrite each other's bytes.

use super::figures::Figure;
use super::sift::{self, Ball, Sieve, Sifter};
use crate::mesh::Mesh;
use crate::meter::{Rec, Tally};
use crate::model::Sides;
use crate::props::{Group, Layer, Props, Thing};

struct Batch {
    corners: wgpu::Buffer,
    order: wgpu::Buffer,
    things: wgpu::Buffer,
    indices: u32,
    count: u32,
    layer: Layer,
    part: u32,
    /// A model: it has its own mesh and pipelines, `corners` and `order` stay empty.
    figure: Option<Box<Figure>>,
    sifted: bool,
    /// The ball round the mesh, for a sifted group.
    ball: Ball,
    /// Built before the first sifting, and anew when `things` or the mesh changed.
    sieve: Option<Box<Sieve>>,
}

/// One eye's sifting: the pipeline, its group 0, and the parts left out.
#[derive(Clone, Copy)]
pub struct Sifting<'a> {
    pub sifter: &'a Sifter,
    pub frame: &'a wgpu::BindGroup,
    pub eye: usize,
    pub hidden: u32,
}

/// Which things of a sifted group a draw takes.
#[derive(Clone, Copy)]
pub enum Seen {
    All,
    /// Those kept for this eye (`Batches::sift`).
    By(usize),
}

/// Bytes on their way into a buffer: `len` of them from `from` of `Load::bytes` to `at`.
struct Move {
    to: wgpu::Buffer,
    at: u64,
    from: u64,
    len: u64,
}

/// What a frame has to take to the card. Kept, so a settled scene asks for no memory.
#[derive(Default)]
pub struct Load {
    bytes: Vec<u8>,
    moves: Vec<Move>,
}

pub struct Batches {
    list: Vec<Batch>,
    /// The stamp of `Props` up to which all is on the card.
    seen: u64,
    load: Load,
    staging: wgpu::Buffer,
    /// Bytes of `staging` taken by orders not yet sent.
    used: u64,
}

const USE_CORNERS: wgpu::BufferUsages = wgpu::BufferUsages::VERTEX;
/// A sifted group's things are read by the sifting too.
const USE_SIFTED: wgpu::BufferUsages =
    wgpu::BufferUsages::VERTEX.union(wgpu::BufferUsages::STORAGE);
const USE_ORDER: wgpu::BufferUsages = wgpu::BufferUsages::INDEX;
const USE_STAGING: wgpu::BufferUsages = wgpu::BufferUsages::COPY_SRC;

/// An empty buffer of `size` bytes that can be copied into.
fn room(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("things"),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A buffer of just these bytes, that can be copied into.
fn filled(device: &wgpu::Device, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    super::filled(
        device,
        "things",
        bytes,
        usage | wgpu::BufferUsages::COPY_DST,
    )
}

/// Whether a buffer was too small and is a new, empty one now: all has to go in again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Kept,
    New,
}

/// Grows in powers of two, so a growing group does not ask for a buffer every frame.
fn fit(
    device: &wgpu::Device,
    buffer: &mut wgpu::Buffer,
    need: usize,
    usage: wgpu::BufferUsages,
) -> Fit {
    if need as u64 <= buffer.size() {
        return Fit::Kept;
    }
    *buffer = room(device, (need as u64).next_power_of_two(), usage);
    Fit::New
}

impl Load {
    pub fn push(&mut self, to: &wgpu::Buffer, at: usize, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.moves.push(Move {
            to: to.clone(),
            at: at as u64,
            from: self.bytes.len() as u64,
            len: bytes.len() as u64,
        });
        self.bytes.extend_from_slice(bytes);
    }
}

impl Batch {
    fn new(device: &wgpu::Device, group: &Group) -> Self {
        let none = Mesh::default();
        let mesh = if group.figure().is_some() {
            &none
        } else {
            group.mesh()
        };
        let figure = group.figure().map(|f| Box::new(Figure::new(device, f)));
        let sifted = group.sifted();
        Self {
            figure,
            sifted,
            ball: if sifted {
                sift::ball(mesh)
            } else {
                Ball::default()
            },
            sieve: None,
            corners: filled(device, bytemuck::cast_slice(&mesh.corners), USE_CORNERS),
            order: filled(device, bytemuck::cast_slice(&mesh.order), USE_ORDER),
            things: filled(
                device,
                bytemuck::cast_slice(group.things()),
                if sifted { USE_SIFTED } else { USE_CORNERS },
            ),
            indices: mesh.order.len() as u32,
            count: group.things().len() as u32,
            layer: group.layer(),
            part: group.part(),
        }
    }

    /// Takes what changed in `group` after the stamp `seen`.
    fn follow(&mut self, device: &wgpu::Device, group: &Group, seen: u64, load: &mut Load) {
        if group.figure().is_none() {
            self.figure = None;
        }
        if let Some(figure) = &mut self.figure {
            figure.follow(device, group, seen, load);
        } else if group.shaped() > seen {
            let mesh = group.mesh();
            let corners: &[u8] = bytemuck::cast_slice(&mesh.corners);
            let order: &[u8] = bytemuck::cast_slice(&mesh.order);
            fit(device, &mut self.corners, corners.len(), USE_CORNERS);
            fit(device, &mut self.order, order.len(), USE_ORDER);
            load.push(&self.corners, 0, corners);
            load.push(&self.order, 0, order);
            self.indices = mesh.order.len() as u32;
            if self.sifted {
                self.ball = sift::ball(mesh);
                self.sieve = None;
            }
        }

        let things = group.things();
        self.count = things.len() as u32;
        let all: &[u8] = bytemuck::cast_slice(things);
        let usage = if self.sifted { USE_SIFTED } else { USE_CORNERS };
        if fit(device, &mut self.things, all.len(), usage) == Fit::New {
            self.sieve = None;
            load.push(&self.things, 0, all);
            return;
        }
        for run in group.since(seen) {
            let at = run.start * size_of::<Thing>();
            load.push(&self.things, at, bytemuck::cast_slice(&things[run]));
        }
    }
}

impl Batches {
    pub fn new(device: &wgpu::Device, props: &Props) -> Self {
        let groups = props.groups().iter();
        Self {
            list: groups.map(|group| Batch::new(device, group)).collect(),
            seen: props.stamp(),
            load: Load::default(),
            staging: room(device, 4, USE_STAGING),
            used: 0,
        }
    }

    /// Brings the card up to date with `props`, by copies recorded into `orders`. A scene
    /// that changed nothing costs one comparison.
    pub fn follow(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        orders: &mut wgpu::CommandEncoder,
        props: &Props,
    ) {
        if props.stamp() == self.seen {
            return;
        }
        for (i, group) in props.groups().iter().enumerate() {
            if i == self.list.len() {
                self.list.push(Batch::new(device, group));
                continue;
            }
            if group.changed() > self.seen {
                self.list[i].follow(device, group, self.seen, &mut self.load);
            }
        }
        self.seen = props.stamp();
        self.send(device, queue, orders);
    }

    fn send(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        orders: &mut wgpu::CommandEncoder,
    ) {
        let len = self.load.bytes.len() as u64;
        if len == 0 {
            return;
        }
        // Orders recorded before keep the old buffer alive.
        let need = self.used + len;
        if need > self.staging.size() {
            self.staging = room(device, need.next_power_of_two(), USE_STAGING);
        }
        queue.write_buffer(&self.staging, self.used, &self.load.bytes);
        for m in self.load.moves.drain(..) {
            orders.copy_buffer_to_buffer(&self.staging, self.used + m.from, &m.to, m.at, m.len);
        }
        self.load.bytes.clear();
        self.used = need;
    }

    /// The orders are on their way: their bytes may be written over.
    pub fn sent(&mut self) {
        self.used = 0;
    }

    /// Whether a model is among the groups.
    pub fn models(&self) -> bool {
        self.list.iter().any(|b| b.figure.is_some())
    }

    /// Draws the models of a `wanted` layer whose part is not hidden, those of `sides`.
    pub fn draw_models(
        &self,
        pass: &mut wgpu::RenderPass,
        tally: &mut Tally,
        hidden: u32,
        sides: Sides,
        wanted: impl Fn(Layer) -> bool,
    ) {
        for batch in &self.list {
            let shown = wanted(batch.layer) && hidden >> batch.part.min(31) & 1 == 0;
            let Some(figure) = &batch.figure else {
                continue;
            };
            let count = batch.count.min(figure.most);
            if !shown || count == 0 || figure.sides != sides {
                continue;
            }
            pass.set_bind_group(2, &figure.group, &[]);
            pass.set_vertex_buffer(0, figure.corners.slice(..));
            pass.set_vertex_buffer(1, batch.things.slice(..));
            pass.set_index_buffer(figure.order.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..figure.indices, 0, 0..count);
            tally.draw(u64::from(figure.indices / 3), u64::from(count));
        }
    }

    /// Keeps of every sifted group shown what eye `eye` sees; `frame` is that eye's group 0.
    pub fn sift(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, rec: &mut Rec, by: Sifting) {
        let Sifting {
            sifter,
            frame,
            eye,
            hidden,
        } = by;
        let shown = |b: &&mut Batch| {
            let empty = b.count == 0 || b.indices == 0;
            b.sifted && !empty && hidden >> b.part.min(31) & 1 == 0
        };
        for batch in self.list.iter_mut().filter(shown) {
            let sieve = batch.sieve.get_or_insert_with(|| {
                Box::new(sifter.sieve(device, &batch.things, batch.indices, batch.ball))
            });
            sieve.begin(&mut self.load, rec.orders, eye, batch.count);
        }
        if !self.list.iter_mut().any(|b| shown(&b)) {
            return;
        }
        self.send(device, queue, rec.orders);
        rec.compute("sift", |pass, _| {
            pass.set_pipeline(sifter.pipeline());
            pass.set_bind_group(0, frame, &[]);
            for batch in self.list.iter_mut().filter(shown) {
                if let Some(sieve) = &batch.sieve {
                    sieve.sift(pass, eye, batch.count);
                }
            }
        });
    }

    /// Draws the groups of a `wanted` layer whose part is not hidden.
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        tally: &mut Tally,
        hidden: u32,
        by: Seen,
        wanted: impl Fn(Layer) -> bool,
    ) {
        let seen = |b: &&Batch| {
            let empty = b.count == 0 || b.indices == 0;
            !empty && wanted(b.layer) && hidden >> b.part.min(31) & 1 == 0
        };
        for batch in self.list.iter().filter(seen) {
            pass.set_vertex_buffer(0, batch.corners.slice(..));
            pass.set_vertex_buffer(1, batch.things.slice(..));
            pass.set_index_buffer(batch.order.slice(..), wgpu::IndexFormat::Uint32);
            match (by, &batch.sieve) {
                (Seen::By(eye), Some(sieve)) => {
                    let (kept, order) = sieve.kept(eye);
                    pass.set_vertex_buffer(1, kept.slice(..));
                    pass.draw_indexed_indirect(order, 0);
                }
                _ => pass.draw_indexed(0..batch.indices, 0, 0..batch.count),
            }
            // As many as there are: how few an eye keeps only the card knows.
            tally.draw(u64::from(batch.indices / 3), u64::from(batch.count));
        }
    }
}

#[cfg(test)]
mod tests {
    // The measured time is the point of the test.
    #![allow(clippy::print_stderr)]

    use std::time::{Duration, Instant};

    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::gpu::Gpu;
    use crate::mesh;
    use crate::pick::Picker;
    use crate::props::Id;

    const THINGS: usize = 10_000;
    const CHANGED: usize = 200;
    const FRAMES: usize = 300;

    /// The middle of the frames: other processes spoil some.
    fn median(mut times: Vec<Duration>) -> f64 {
        times.sort();
        times[times.len() / 2].as_secs_f64() * 1e3
    }

    #[test]
    #[ignore = "a measurement: cargo test --release -- --ignored --nocapture"]
    fn two_hundred_changes_among_ten_thousand_are_quick() {
        crate::turn::wait();
        let gpu = Gpu::own().expect("a Vulkan driver");
        let thing = |x: f32| Thing::new(Affine3A::from_translation(Vec3::X * x), Vec3::ONE);
        let mut props = Props::default();
        let things = (0..THINGS).map(|i| thing(i as f32)).collect();
        props.add(0, Layer::Solid, mesh::block(0.02), things);
        let mut batches = Batches::new(&gpu.device, &props);
        let mut picker = Picker::new(&props);

        // Changes spread over all, the worst for copies. `changes` 0: the frame's own cost.
        let mut frames = |changes: usize| {
            let (mut card, mut read) = (Vec::new(), Vec::new());
            for frame in 0..FRAMES {
                let start = Instant::now();
                for i in 0..changes {
                    let number = (i * THINGS / CHANGED + frame) % THINGS;
                    props.set(Id::new(0, number), thing(frame as f32));
                }
                let mut orders = gpu.device.create_command_encoder(&Default::default());
                batches.follow(&gpu.device, &gpu.queue, &mut orders, &props);
                gpu.queue.submit([orders.finish()]);
                batches.sent();
                card.push(start.elapsed());

                let start = Instant::now();
                picker.follow(&props);
                read.push(start.elapsed());
                gpu.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("the card");
            }
            (median(card), median(read))
        };
        let (idle, idle_read) = frames(0);
        let (card, read) = frames(CHANGED);
        eprintln!("no change {idle:.4} ms, {CHANGED} changed {card:.4} ms");
        eprintln!("picker: no change {idle_read:.4} ms, {CHANGED} changed {read:.4} ms");
        assert!(card - idle < 0.2, "{} ms", card - idle);
    }
}
