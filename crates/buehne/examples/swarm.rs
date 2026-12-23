//! Four small pictures of swarms that answer to music: snow that stays, sparks off an anvil,
//! ink in water, trails of light in a neon room. A sheet of four moments each, and one of all.
//!
//!   cargo run --release -p klang-buehne --example swarm -- <folder> [name]
//!
//! What 0, 10 000 and 100 000 particles cost a frame, stepping and drawing apart:
//!
//!   cargo run --release -p klang-buehne --example swarm -- cost [width height]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "swarm/scenes.rs"]
mod scenes;

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::wgpu;
use scenes::{Kind, Small};

/// One tile of a sheet.
const SIZE: [u32; 2] = [640, 360];
const FRAME: f32 = 1.0 / 60.0;
/// Before the pictures, frames go by this far apart: the most one frame steps.
const HURRY: f32 = 4.0 * FRAME;
/// Beats a second.
const BEATS: f32 = 2.0;
const MOST_TIMED: usize = 40;
const COUNTS: [u32; 3] = [0, 10_000, 100_000];

/// A steady beat, a wandering melody.
fn heard(time: f32) -> Heard {
    let beat = (time * BEATS).fract();
    let low = (1.0 - beat).powi(3);
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        let n = i as f32;
        let wander = 0.5 + 0.45 * (time * (1.3 + n * 0.17) + n * 2.1).sin();
        *band = (wander * wander * (1.0 - n * 0.012) + low * (1.0 - n / 8.0).max(0.0)).min(1.0);
    }
    Heard {
        level: 0.4 + 0.5 * low,
        low,
        mid: 0.5 + 0.4 * (time * 1.7).sin(),
        high: (1.0 - (time * BEATS * 2.0).fract()).powi(3),
        beats: (time * BEATS) as i32,
        bands,
        running: true,
    }
}

/// A picture on its stage, and the song it hears.
struct Play {
    stage: Stage,
    scene: Small,
    ear: Ear,
    time: f32,
}

impl Play {
    fn new(gpu: &Gpu, scene: Small, quality: Quality) -> Self {
        let stage = Stage::new(gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
        Self {
            stage,
            scene,
            ear: Ear::default(),
            time: 0.0,
        }
    }

    /// Hears on `seconds` and draws what is then seen by `draw`.
    fn frame<T>(&mut self, seconds: f32, draw: impl FnOnce(&mut Stage, &Now) -> T) -> T {
        // The ear at the pace of frames, however far apart the pictures are.
        let steps = (seconds / FRAME).round().max(1.0);
        for _ in 0..steps as u32 {
            self.time += seconds / steps;
            self.ear.hear(&heard(self.time), seconds / steps);
        }
        let setting = self.scene.step(seconds, &self.ear.sound);
        let now = Now {
            props: self.scene.props(),
            setting: &setting,
            sound: &self.ear.sound,
            time: self.time,
        };
        draw(&mut self.stage, &now)
    }
}

/// Four moments of one picture.
fn moments(gpu: &Gpu, kind: Kind) -> Vec<Vec<u8>> {
    let mut play = Play::new(gpu, Small::new(kind), Quality::HIGH);
    let view = kind.view(SIZE[0] as f32 / SIZE[1] as f32);
    let picture = |play: &mut Play, seconds: f32| {
        play.frame(seconds, |stage, now| {
            still(gpu, stage, &[view], SIZE, now)
                .expect("a picture")
                .remove(0)
        })
    };
    let (first, apart) = kind.times();
    (0..4)
        .map(|i| {
            let mut left = if i == 0 { first } else { apart };
            while left > HURRY {
                picture(&mut play, HURRY);
                left -= HURRY;
            }
            picture(&mut play, left)
        })
        .collect()
}

/// `tiles` in rows of `columns`.
fn sheet(path: &Path, columns: usize, tiles: &[Vec<u8>]) {
    let [wide, high] = SIZE.map(|n| n as usize);
    let rows = tiles.len().div_ceil(columns);
    let mut all = vec![0; wide * columns * high * rows * 4];
    for (i, tile) in tiles.iter().enumerate() {
        let (column, row) = (i % columns, i / columns);
        for (y, line) in tile.chunks_exact(wide * 4).enumerate() {
            let at = ((row * high + y) * wide * columns + column * wide) * 4;
            all[at..at + line.len()].copy_from_slice(line);
        }
    }
    let file = std::fs::File::create(path).expect("a file");
    let size = [wide * columns, high * rows].map(|n| n as u32);
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(&all).expect("a picture");
}

fn pictures(gpu: &Gpu, folder: &Path, only: Option<&str>) {
    std::fs::create_dir_all(folder).expect("a folder");
    let mut all = Vec::new();
    for kind in Kind::ALL {
        if only.is_some_and(|name| name != kind.name()) {
            continue;
        }
        let tiles = moments(gpu, kind);
        sheet(&folder.join(format!("{}.png", kind.name())), 2, &tiles);
        println!("{}", kind.name());
        all.extend(tiles);
    }
    if only.is_none() {
        sheet(&folder.join("alle.png"), 4, &all);
    }
}

fn median(mut all: Vec<f32>) -> f32 {
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(0.0)
}

/// A texture to draw into that nobody looks at.
fn canvas(gpu: &Gpu, size: [u32; 2]) -> wgpu::TextureView {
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
    texture.create_view(&Default::default())
}

/// Median milliseconds of a frame of `kind` with `count` particles: all, stepping, drawing
/// light (stuff is drawn within the scene's pass).
fn timed(gpu: &Gpu, kind: Kind, count: u32, size: [u32; 2]) -> [f32; 4] {
    let mut play = Play::new(gpu, Small::crowded(kind, count), Quality::HIGH);
    let target = canvas(gpu, size);
    let view = kind.view(size[0] as f32 / size[1] as f32);
    let draw = |play: &mut Play, seconds| {
        play.frame(seconds, |stage, now| {
            let mut orders = gpu.device.create_command_encoder(&Default::default());
            let shot = Shot {
                view,
                target: &target,
                size,
            };
            stage.draw(gpu, &mut orders, &[shot], now);
            gpu.queue.submit([orders.finish()]);
            stage.sent(gpu);
        })
    };
    // Until all are born.
    for _ in 0..90 {
        draw(&mut play, HURRY);
    }
    play.stage.meter(gpu);

    let mut times: [Vec<f32>; 4] = Default::default();
    for _ in 0..MOST_TIMED {
        draw(&mut play, FRAME);
        let spent: Spent = play.stage.spent(gpu);
        let of = |name: &str| {
            let passes = spent.passes.iter().filter(|p| p.0 == name);
            passes.fold(0.0, |sum, p| sum + p.1)
        };
        let all = spent.card_ms.unwrap_or(0.0);
        for (to, ms) in times
            .iter_mut()
            .zip([all, of("herd"), of("swarm"), of("scene")])
        {
            to.push(ms);
        }
    }
    times.map(median)
}

fn cost(size: [u32; 2]) {
    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    println!("Card:   {}", gpu.name);
    println!("Driver: {}", gpu.driver);
    println!(
        "Size:   {}x{}, HIGH, median of {MOST_TIMED} frames, ms",
        size[0], size[1]
    );
    println!(
        "{:<8} {:>9} {:>8} {:>8} {:>8} {:>8}",
        "picture", "particles", "frame", "step", "light", "scene"
    );
    // Sparks are light in their own pass, snow is stuff within the scene's.
    for kind in [Kind::Sparks, Kind::Snow] {
        for count in COUNTS {
            let [all, step, light, scene] = timed(&gpu, kind, count, size);
            println!(
                "{:<8} {count:>9} {all:>8.2} {step:>8.2} {light:>8.2} {scene:>8.2}",
                kind.name()
            );
        }
    }
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["cost"] => cost([3840, 2160]),
        ["cost", width, height] => {
            let number = |n: &str| n.parse().expect("width and height");
            cost([number(width), number(height)]);
        }
        [folder] => pictures(&Gpu::own().expect("a Vulkan driver"), folder.as_ref(), None),
        [folder, name] => {
            let gpu = Gpu::own().expect("a Vulkan driver");
            pictures(&gpu, folder.as_ref(), Some(name));
        }
        _ => println!("swarm <folder> [name] | swarm cost [width height]"),
    }
}
