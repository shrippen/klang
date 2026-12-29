//! The looks at the ride that are worth one, and what a frame of each is made of. Shared by
//! `look.rs`, `cost.rs` and `tests/cost.rs`.
// Each of them uses a part.
#![allow(dead_code)]

use std::collections::BTreeMap;

use klang_buehne::gpu::Gpu;
use klang_buehne::meter::Spent;
use klang_buehne::picture::Picture;
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::{Line, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::ride::{self, Ride};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::view::View;
use klang_buehne::wgpu;

pub const FRAME: f32 = 1.0 / 60.0;

/// Name, second of the ride, and the song heard from then on; in the order ridden.
pub const LOOKS: [(&str, f32, i32); 8] = [
    ("stadt", 12.0, 0),
    ("grenze", 49.0, 0),
    ("bahnsteig", 60.4, 1),
    ("bergwerk", 75.0, 1),
    ("fahrt", 77.6, 2),
    ("loch", 92.0, 2),
    ("kaverne", 151.5, 1),
    ("kueste", 190.0, 4),
];

/// Frames of a look measured at most.
pub const MOST_FRAMES: usize = 150;

pub const TIERS: [(&str, Quality); 4] = [
    ("high", Quality::HIGH),
    ("middle", Quality::MIDDLE),
    ("low", Quality::LOW),
    ("plain", Quality::PLAIN),
];

fn heard(time: f32) -> Heard {
    let beat = (time * 2.0).fract();
    let low = (1.0 - beat).powi(2);
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        let n = i as f32;
        *band = (0.45 + 0.4 * (time * (1.0 + n * 0.21) + n).sin()) * (1.0 - n * 0.012);
    }
    Heard {
        level: 0.6,
        low,
        mid: 0.5 + 0.3 * (time * 1.7).sin(),
        high: (1.0 - (time * 4.0).fract()).powi(3),
        beats: (time * 2.0) as i32,
        bands,
        running: true,
    }
}

/// Light ground with dark bars for writing: stands in for the pictures the player draws.
fn words(width: u32, height: u32, seed: i32) -> Picture {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            // Two lines of "words", each a run of letters and gaps.
            let (column, line) = (x * 24 / width, y * 8 / height);
            let letter = (line == 2 || line == 3 || line == 5)
                && (2..22).contains(&column)
                && (column as i32 * 7 + line as i32 / 4 + seed) % 6 != 0
                && x % (width / 24) > width / 120;
            let ground = if y > height * 7 / 8 {
                [204, 36, 29]
            } else {
                [251, 241, 199]
            };
            let [r, g, b] = if letter { [20, 19, 18] } else { ground };
            pixels.extend([r, g, b, 255]);
        }
    }
    Picture::colour(width, height, &pixels).expect("a picture that fits")
}

/// The ride as far as it has gone, with the song heard on it.
pub struct Trip {
    pub ride: Ride,
    pub ear: Ear,
    time: f32,
}

impl Trip {
    /// At the start: five songs queued, the first one's cover on the wall.
    pub fn new(stage: &mut Stage) -> Self {
        let kinds = [Kind::City, Kind::Mine, Kind::Hole, Kind::City, Kind::Coast];
        let mut ride = Ride::default();
        ride.line = Line {
            stops: (0..5)
                .map(|key| Stop {
                    key,
                    kind: kinds[key as usize],
                    dawn: Default::default(),
                })
                .collect(),
            current: Some(0),
            left: Some(60.0),
            running: true,
            again: false,
            bpm: Some(120.0),
        };
        stage
            .picture(ride::COVER, words(512, 512, 3))
            .expect("room");
        Self {
            ride,
            ear: Ear::default(),
            time: 0.0,
        }
    }

    /// One frame further on. A look's song is heard from the look before it on, at the same
    /// second however the frames are asked for.
    pub fn frame(&mut self, stage: &mut Stage) -> Setting {
        let next = LOOKS.iter().find(|look| self.time < look.1);
        if let Some(&(name, _, key)) = next
            && self.ride.line.current != Some(key)
            && name != "bahnsteig"
        {
            (self.ride.line.current, self.ride.line.left) = (Some(key), Some(200.0));
        }
        self.stay(stage)
    }

    /// One frame further on with the song that is heard, whichever look comes next.
    pub fn stay(&mut self, stage: &mut Stage) -> Setting {
        self.time += FRAME;
        self.ear.hear(&heard(self.time), FRAME);
        let setting = self.ride.step(FRAME, &self.ear.sound);
        self.ride.line.left = self.ride.line.left.map(|l| (l - FRAME).max(0.0));
        if let Some((slot, key)) = self.ride.sign_wanted() {
            stage.picture(slot, words(880, 172, key)).expect("room");
        }
        setting
    }

    /// Rides on to the second `until` of a look in `LOOKS`.
    pub fn to(&mut self, stage: &mut Stage, until: f32) -> Setting {
        let mut setting = None;
        while self.time < until {
            setting = Some(self.frame(stage));
        }
        setting.expect("time went by")
    }
}

/// A picture nobody looks at, to draw frames into that are only measured.
pub struct Canvas {
    target: wgpu::TextureView,
    size: [u32; 2],
}

impl Canvas {
    pub fn new(gpu: &Gpu, size: [u32; 2]) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            target: texture.create_view(&Default::default()),
            size,
        }
    }

    /// Draws and submits one frame. Returns the milliseconds the CPU took for `draw`.
    pub fn draw(&self, gpu: &Gpu, stage: &mut Stage, trip: &Trip, setting: &Setting) -> f32 {
        let view = trip.ride.view(self.size[0] as f32 / self.size[1] as f32);
        let now = Now {
            props: trip.ride.props(),
            setting,
            sound: &trip.ear.sound,
            time: trip.ride.time(),
        };
        self.shoot(gpu, stage, view, &now)
    }

    /// As `draw`, of any scene.
    pub fn shoot(&self, gpu: &Gpu, stage: &mut Stage, view: View, now: &Now) -> f32 {
        let shot = Shot {
            view,
            target: &self.target,
            size: self.size,
        };
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let start = std::time::Instant::now();
        stage.draw(gpu, &mut orders, &[shot], now);
        let took = start.elapsed().as_secs_f32() * 1e3;
        gpu.queue.submit([orders.finish()]);
        stage.sent(gpu);
        took
    }
}

/// Bytes of all textures and of all buffers on the device.
fn held(gpu: &Gpu) -> [u64; 2] {
    let hal = gpu.device.get_internal_counters().hal;
    [hal.texture_memory, hal.buffer_memory].map(|c| c.read().max(0) as u64)
}

/// A stage that is measured, on a device of its own: only so are its bytes its own.
pub struct Bench {
    pub gpu: Gpu,
    pub stage: Stage,
    pub canvas: Canvas,
    /// Held by what measures: canvas and meter.
    besides: [u64; 2],
}

impl Bench {
    pub fn new(size: [u32; 2], quality: Quality) -> Self {
        Self::of(size, quality, &Ride::default())
    }

    /// A stage for `scene`.
    pub fn of(size: [u32; 2], quality: Quality, scene: &dyn Scene) -> Self {
        let gpu = Gpu::own_metered().expect("a Vulkan driver");
        let canvas = Canvas::new(&gpu, size);
        let mut stage = Stage::new(&gpu, scene, quality).unwrap_or_else(|why| panic!("{why}"));
        let before = held(&gpu);
        stage.meter(&gpu);
        let meter = [0, 1].map(|i| held(&gpu)[i] - before[i]);
        // The canvas: four bytes a pixel.
        let canvas_bytes = u64::from(size[0]) * u64::from(size[1]) * 4;
        Self {
            gpu,
            stage,
            canvas,
            besides: [canvas_bytes + meter[0], meter[1]],
        }
    }

    /// The counts of the frame last drawn, by name. They are the same on every run, but for
    /// `fragment_runs`, which vary by up to 0.8 %.
    pub fn counts(&self, spent: &Spent) -> BTreeMap<String, u64> {
        // What wgpu only drops once the card is done with it must be gone.
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let bytes = held(&self.gpu);
        let mut counts = vec![
            ("draws", spent.tally.draws),
            ("triangles", spent.tally.triangles),
            ("copies", spent.tally.copies),
            ("lamps", spent.tally.lamps),
            ("texture_bytes", bytes[0] - self.besides[0]),
            ("buffer_bytes", bytes[1] - self.besides[1]),
        ];
        if let Some([vertex, fragment]) = spent.runs {
            counts.extend([("vertex_runs", vertex), ("fragment_runs", fragment)]);
        }
        counts.into_iter().map(|(n, v)| (n.into(), v)).collect()
    }
}
