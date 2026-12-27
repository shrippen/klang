//! What the examples of small pictures do (`clouds.rs`, `water.rs`, `swarm.rs`, `land.rs`):
//! read the call, let a song play, save sheets of moments, meter frames.
//!
//!   run ─┬─ <folder> [name] ─► Sheets::save ─► Sheets::moments ─┬─► Play::frame
//!        └─ cost [w h] ──────► card ─────────► metered ─────────┘
// Each of them uses a part.
#![allow(dead_code)]
// The names of the pictures and the card are printed.
#![allow(clippy::print_stdout)]

use std::path::{Path, PathBuf};

use klang_buehne::gpu::Gpu;
use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::View;

use crate::small::{canvas, heard, median, sheet};

pub const FRAME: f32 = 1.0 / 60.0;
/// Before the pictures, frames go by this far apart: the most one frame steps.
pub const HURRY: f32 = 4.0 * FRAME;
pub const TIERS: [(&str, Quality); 4] = [
    ("high", Quality::HIGH),
    ("middle", Quality::MIDDLE),
    ("low", Quality::LOW),
    ("plain", Quality::PLAIN),
];
/// What `cost` measures without a size.
const COST_SIZE: [u32; 2] = [3840, 2160];

/// How a scene goes through a frame longer than `FRAME`; the ear always goes frame by frame.
#[derive(Clone, Copy)]
pub enum Steps {
    EachFrame,
    Once,
}

/// A picture on its stage, and the song it hears.
pub struct Play<S: Scene> {
    stage: Stage,
    scene: S,
    steps: Steps,
    ear: Ear,
    time: f32,
}

impl<S: Scene> Play<S> {
    pub fn new(gpu: &Gpu, scene: S, quality: Quality, steps: Steps) -> Self {
        let stage = Stage::new(gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
        Self {
            stage,
            scene,
            steps,
            ear: Ear::default(),
            time: 0.0,
        }
    }

    /// Hears on `seconds` and draws what is then seen by `draw`.
    fn frame<T>(&mut self, seconds: f32, draw: impl FnOnce(&mut Stage, &Now) -> T) -> T {
        let count = (seconds / FRAME).round().max(1.0);
        let step = seconds / count;
        let mut setting = None;
        for _ in 0..count as u32 {
            self.time += step;
            self.ear.hear(&heard(self.time), step);
            if let Steps::EachFrame = self.steps {
                setting = Some(self.scene.step(step, &self.ear.sound));
            }
        }
        let setting = setting.unwrap_or_else(|| self.scene.step(seconds, &self.ear.sound));
        let now = Now {
            props: self.scene.props(),
            setting: &setting,
            sound: &self.ear.sound,
            time: self.time,
        };
        draw(&mut self.stage, &now)
    }
}

/// What becomes of the frames gone by in a hurry before a picture.
#[derive(Clone, Copy)]
pub enum Hurried {
    /// The card remembers them (particles, rings): each is drawn.
    Drawn,
    /// Only the scene steps; the picture is one `FRAME` after them.
    Unseen,
}

/// Which pictures a sheet has besides the four moments in HIGH.
#[derive(Clone, Copy)]
pub enum Also {
    LowAndPlain,
    Nothing,
}

/// The sheets of an example's pictures.
pub struct Sheets {
    /// One tile.
    pub size: [u32; 2],
    pub also: Also,
    pub hurried: Hurried,
}

impl Sheets {
    pub fn aspect(&self) -> f32 {
        self.size[0] as f32 / self.size[1] as f32
    }

    /// `count` moments of one picture: the first after `times.0` seconds, then `times.1`
    /// apart.
    pub fn moments<S: Scene>(
        &self,
        gpu: &Gpu,
        mut play: Play<S>,
        view: View,
        (first, apart): (f32, f32),
        count: usize,
    ) -> Vec<Vec<u8>> {
        let picture = |play: &mut Play<S>, seconds: f32| {
            play.frame(seconds, |stage, now| {
                still(gpu, stage, &[view], self.size, now)
                    .expect("a picture")
                    .remove(0)
            })
        };
        (0..count)
            .map(|i| {
                let mut left = if i == 0 { first } else { apart };
                while left > HURRY {
                    match self.hurried {
                        Hurried::Drawn => drop(picture(&mut play, HURRY)),
                        Hurried::Unseen => play.frame(HURRY, |_, _| ()),
                    }
                    left -= HURRY;
                }
                let last = match self.hurried {
                    Hurried::Drawn => left,
                    Hurried::Unseen => FRAME,
                };
                picture(&mut play, last)
            })
            .collect()
    }

    /// A sheet for each of `kinds`, or for the one named `only`, and one of all.
    pub fn save<K: Copy>(
        &self,
        folder: &Path,
        only: Option<&str>,
        kinds: &[(&str, K)],
        moments: impl Fn(K, Quality, usize) -> Vec<Vec<u8>>,
    ) {
        std::fs::create_dir_all(folder).expect("a folder");
        let mut all = Vec::new();
        for &(name, kind) in kinds {
            if only.is_some_and(|only| only != name) {
                continue;
            }
            let tiles = moments(kind, Quality::HIGH, 4);
            sheet(&folder.join(format!("{name}.png")), self.size, 2, &tiles);
            if let Also::LowAndPlain = self.also {
                for (tier, quality) in &TIERS[2..] {
                    let one = moments(kind, *quality, 1);
                    let file = format!("{name}-{tier}.png");
                    sheet(&folder.join(file), self.size, 1, &one);
                }
            }
            println!("{name}");
            all.extend(tiles);
        }
        if only.is_none() {
            sheet(&folder.join("alle.png"), self.size, 4, &all);
        }
    }
}

/// A card that meters, and what heads its table. `note` stands before the median.
pub fn card(size: [u32; 2], frames: usize, note: &str) -> Gpu {
    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    println!("Card:   {}", gpu.name);
    println!("Driver: {}", gpu.driver);
    println!(
        "Size:   {}x{}, {note}median of {frames} frames, ms",
        size[0], size[1]
    );
    gpu
}

/// What each of `frames` frames spent, after those of `warm`: how many, how far apart.
pub fn metered<S: Scene>(
    gpu: &Gpu,
    mut play: Play<S>,
    view: View,
    size: [u32; 2],
    warm: &[(usize, f32)],
    frames: usize,
) -> Vec<Spent> {
    let target = canvas(gpu, size);
    let draw = |play: &mut Play<S>, seconds| {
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
    for &(count, seconds) in warm {
        for _ in 0..count {
            draw(&mut play, seconds);
        }
    }
    play.stage.meter(gpu);

    (0..frames)
        .map(|_| {
            draw(&mut play, FRAME);
            play.stage.spent(gpu)
        })
        .collect()
}

/// Median milliseconds of the whole frames, and of the passes `names`.
pub fn medians<const N: usize>(frames: &[Spent], names: [&str; N]) -> (f32, [f32; N]) {
    let all = frames.iter().map(|s| s.card_ms.unwrap_or(0.0)).collect();
    let passes = names.map(|name| {
        let of = |spent: &Spent| {
            let named = spent.passes.iter().filter(|p| p.0 == name);
            named.fold(0.0, |sum, p| sum + p.1)
        };
        median(frames.iter().map(of).collect())
    });
    (median(all), passes)
}

/// Does what the call asks: `<folder> [name]` pictures, `cost [width height]` numbers.
pub fn run(
    example: &str,
    cost: impl FnOnce([u32; 2]),
    pictures: impl FnOnce(&Gpu, &Path, Option<&str>),
) {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (folder, only) = match words[..] {
        ["cost"] => return cost(COST_SIZE),
        ["cost", width, height] => {
            let number = |n: &str| n.parse().expect("width and height");
            return cost([number(width), number(height)]);
        }
        [folder] => (PathBuf::from(folder), None),
        [folder, name] => (PathBuf::from(folder), Some(name)),
        _ => return println!("{example} <folder> [name] | {example} cost [width height]"),
    };
    pictures(&Gpu::own().expect("a Vulkan driver"), &folder, only);
}
