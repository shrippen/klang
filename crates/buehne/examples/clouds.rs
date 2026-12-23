//! Four small pictures of what hangs in the air (`Scene::clouds`), answering to music:
//! a thunderstorm lit from within, smoke in a spot's cone, a camp fire with sparks, ink in
//! water. A sheet of four moments each, one of all, and each in LOW and PLAIN.
//!
//!   cargo run --release -p klang-buehne --example clouds -- <folder> [name]
//!
//! What a frame of each costs, the clouds' passes apart, per tier:
//!
//!   cargo run --release -p klang-buehne --example clouds -- cost [width height]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "clouds/scenes.rs"]
mod scenes;
#[path = "shared/small.rs"]
mod small;

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::still::still;
use scenes::{Kind, Small};
use small::{canvas, heard, median, sheet};

/// One tile of a sheet.
const SIZE: [u32; 2] = [640, 360];
const FRAME: f32 = 1.0 / 60.0;
/// Before the pictures, frames go by this far apart: the most one frame steps.
const HURRY: f32 = 4.0 * FRAME;
const MOST_TIMED: usize = 30;
const TIERS: [(&str, Quality); 4] = [
    ("high", Quality::HIGH),
    ("middle", Quality::MIDDLE),
    ("low", Quality::LOW),
    ("plain", Quality::PLAIN),
];

/// A picture on its stage, and the song it hears.
struct Play {
    stage: Stage,
    scene: Small,
    ear: Ear,
    time: f32,
}

impl Play {
    fn new(gpu: &Gpu, kind: Kind, quality: Quality) -> Self {
        let scene = Small::new(kind);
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
        // Scene and ear at the pace of frames, however far apart the pictures are.
        let steps = (seconds / FRAME).round().max(1.0);
        let step = seconds / steps;
        let mut setting = None;
        for _ in 0..steps as u32 {
            self.time += step;
            self.ear.hear(&heard(self.time), step);
            setting = Some(self.scene.step(step, &self.ear.sound));
        }
        let setting = setting.expect("a step");
        let now = Now {
            props: self.scene.props(),
            setting: &setting,
            sound: &self.ear.sound,
            time: self.time,
        };
        draw(&mut self.stage, &now)
    }
}

/// `count` moments of one picture.
fn moments(gpu: &Gpu, kind: Kind, quality: Quality, count: usize) -> Vec<Vec<u8>> {
    let mut play = Play::new(gpu, kind, quality);
    let view = kind.view(SIZE[0] as f32 / SIZE[1] as f32);
    let picture = |play: &mut Play, seconds: f32| {
        play.frame(seconds, |stage, now| {
            still(gpu, stage, &[view], SIZE, now)
                .expect("a picture")
                .remove(0)
        })
    };
    let (first, apart) = kind.times();
    (0..count)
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

fn pictures(gpu: &Gpu, folder: &Path, only: Option<&str>) {
    std::fs::create_dir_all(folder).expect("a folder");
    let mut all = Vec::new();
    for kind in Kind::ALL {
        if only.is_some_and(|name| name != kind.name()) {
            continue;
        }
        let tiles = moments(gpu, kind, Quality::HIGH, 4);
        sheet(
            &folder.join(format!("{}.png", kind.name())),
            SIZE,
            2,
            &tiles,
        );
        for (tier, quality) in &TIERS[2..] {
            let one = moments(gpu, kind, *quality, 1);
            let file = format!("{}-{tier}.png", kind.name());
            sheet(&folder.join(file), SIZE, 1, &one);
        }
        println!("{}", kind.name());
        all.extend(tiles);
    }
    if only.is_none() {
        sheet(&folder.join("alle.png"), SIZE, 4, &all);
    }
}

/// Median milliseconds of a frame of `kind`: all, the clouds' light, march and laying.
fn timed(gpu: &Gpu, kind: Kind, quality: Quality, size: [u32; 2]) -> [f32; 4] {
    let mut play = Play::new(gpu, kind, quality);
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
    // Until something hangs in the air.
    for _ in 0..60 {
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
        let parts = [all, of("cloud light"), of("cloud march"), of("cloud lay")];
        for (to, ms) in times.iter_mut().zip(parts) {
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
        "Size:   {}x{}, median of {MOST_TIMED} frames, ms",
        size[0], size[1]
    );
    println!(
        "{:<9} {:<7} {:>8} {:>8} {:>8} {:>8} {:>7}",
        "picture", "tier", "frame", "light", "march", "lay", "clouds"
    );
    for kind in Kind::ALL {
        for (tier, quality) in TIERS {
            let [all, light, march, lay] = timed(&gpu, kind, quality, size);
            let share = (light + march + lay) / all.max(1e-6) * 100.0;
            println!(
                "{:<9} {tier:<7} {all:>8.2} {light:>8.2} {march:>8.2} {lay:>8.2} {share:>6.0}%",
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
        _ => println!("clouds <folder> [name] | clouds cost [width height]"),
    }
}
