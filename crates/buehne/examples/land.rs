//! Four small pictures of land (`Scene::land`), answering to music: a pass in the morning, a
//! rain forest, a meadow in summer, a garden at night. A sheet of four moments each, one of
//! all, and each in LOW and PLAIN.
//!
//!   cargo run --release -p klang-buehne --example land -- <folder> [name]
//!
//! What a frame of each costs, with and without its land, per tier:
//!
//!   cargo run --release -p klang-buehne --example land -- cost [width height]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "land/scenes.rs"]
mod scenes;
#[path = "shared/small.rs"]
mod small;

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::land::Land;
use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::still::still;
use scenes::{Kind, Small};
use small::{canvas, heard, median, sheet};

/// One tile of a sheet.
const SIZE: [u32; 2] = [800, 450];
const FRAME: f32 = 1.0 / 60.0;
/// Before the pictures, frames go by this far apart: the most one frame steps.
const HURRY: f32 = 4.0 * FRAME;
const MOST_TIMED: usize = 60;
/// Frames until an idle card runs at full speed.
const WARM: usize = 120;
const TIERS: [(&str, Quality); 4] = [
    ("high", Quality::HIGH),
    ("middle", Quality::MIDDLE),
    ("low", Quality::LOW),
    ("plain", Quality::PLAIN),
];

const TYPES: &str = "
struct Soil { at: vec3f, normal: vec3f, slope: f32, hollow: f32, cover: f32, far: f32 }
struct Gale { way: vec2f, travel: f32, gust: f32, shiver: f32, clock: f32 }
";

/// Whether a scene has its land, or has had it taken away, for measuring.
#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Shown,
    Bare,
}
struct Bared {
    scene: Small,
    ground: Ground,
}

impl Scene for Bared {
    fn shader(&self) -> std::borrow::Cow<'static, str> {
        if self.ground == Ground::Shown {
            return self.scene.shader();
        }
        // Without land the engine has not the types its words speak of.
        (self.scene.shader().into_owned() + TYPES).into()
    }
    fn props(&self) -> &klang_buehne::props::Props {
        self.scene.props()
    }
    fn waters(&self) -> &[klang_buehne::scene::Water] {
        self.scene.waters()
    }
    fn land(&self) -> Option<&Land> {
        self.scene.land().filter(|_| self.ground == Ground::Shown)
    }
    fn step(
        &mut self,
        seconds: f32,
        sound: &klang_buehne::sound::Sound,
    ) -> klang_buehne::scene::Setting {
        self.scene.step(seconds, sound)
    }
}

/// A picture on its stage, and the song it hears.
struct Play {
    stage: Stage,
    scene: Bared,
    ear: Ear,
    time: f32,
}

impl Play {
    fn new(gpu: &Gpu, scene: Small, quality: Quality) -> Self {
        let scene = Bared {
            scene,
            ground: Ground::Shown,
        };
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
    let small = Small::new(kind);
    let view = kind.view(small.land().expect("land"), SIZE[0] as f32 / SIZE[1] as f32);
    let mut play = Play::new(gpu, small, quality);
    let picture = |play: &mut Play| {
        play.frame(FRAME, |stage, now| {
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
                // Only the last frame is drawn: the scene remembers nothing of the card.
                play.frame(HURRY, |_, _| ());
                left -= HURRY;
            }
            picture(&mut play)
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

/// What a frame took: all of it, the shadow maps, and the triangles drawn.
struct Timed {
    all: f32,
    shade: f32,
    triangles: u64,
    draws: u64,
}

/// Median milliseconds of a frame of `kind`, with its land or without.
fn timed(gpu: &Gpu, kind: Kind, quality: Quality, size: [u32; 2], ground: Ground) -> Timed {
    let small = Small::new(kind);
    let view = kind.view(small.land().expect("land"), size[0] as f32 / size[1] as f32);
    let scene = Bared {
        scene: small,
        ground,
    };
    let stage = Stage::new(gpu, &scene, quality).unwrap_or_else(|why| panic!("{why}"));
    let mut play = Play {
        stage,
        scene,
        ear: Ear::default(),
        time: 0.0,
    };
    let target = canvas(gpu, size);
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
    // The plants are sown with the first frame.
    for _ in 0..3 {
        draw(&mut play, HURRY);
    }
    for _ in 0..WARM {
        draw(&mut play, FRAME);
    }
    play.stage.meter(gpu);

    let (mut all, mut shade) = (Vec::new(), Vec::new());
    let (mut triangles, mut draws) = (0, 0);
    for _ in 0..MOST_TIMED {
        draw(&mut play, FRAME);
        let spent: Spent = play.stage.spent(gpu);
        all.push(spent.card_ms.unwrap_or(0.0));
        let maps = spent.passes.iter().filter(|p| p.0 == "shade");
        shade.push(maps.fold(0.0, |sum, p| sum + p.1));
        (triangles, draws) = (spent.tally.triangles, spent.tally.draws);
    }
    Timed {
        all: median(all),
        shade: median(shade),
        triangles,
        draws,
    }
}

fn cost(size: [u32; 2]) {
    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    println!("Card:   {}", gpu.name);
    println!("Driver: {}", gpu.driver);
    println!(
        "Size:   {}x{}, median of {MOST_TIMED} frames, ms",
        size[0], size[1]
    );
    for kind in Kind::ALL {
        let start = std::time::Instant::now();
        drop(Small::new(kind));
        println!(
            "{:<10} land worked out in {:.0} ms",
            kind.name(),
            start.elapsed().as_secs_f32() * 1e3
        );
    }
    println!(
        "{:<10} {:<7} {:>8} {:>8} {:>8} {:>8} {:>6} {:>10} {:>6}",
        "picture", "tier", "frame", "bare", "land", "shade", "land", "triangles", "draws"
    );
    for kind in Kind::ALL {
        for tier in TIERS {
            row(&gpu, kind, tier, size);
        }
    }
}

fn row(gpu: &Gpu, kind: Kind, (tier, quality): (&str, Quality), size: [u32; 2]) {
    let with = timed(gpu, kind, quality, size, Ground::Shown);
    let without = timed(gpu, kind, quality, size, Ground::Bare);
    let part = with.all - without.all;
    let share = part / with.all.max(1e-6) * 100.0;
    let name = kind.name();
    let ms = [with.all, without.all, part, with.shade].map(|ms| format!("{ms:>8.2}"));
    println!(
        "{name:<10} {tier:<7} {} {share:>5.0}% {:>10} {:>6}",
        ms.join(" "),
        with.triangles,
        with.draws,
    );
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
        _ => println!("land <folder> [name] | land cost [width height]"),
    }
}
