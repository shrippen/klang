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

#[path = "shared/gallery.rs"]
mod gallery;
#[path = "land/scenes.rs"]
mod scenes;
#[path = "shared/small.rs"]
mod small;

use gallery::{Also, FRAME, HURRY, Hurried, Play, Sheets, Steps, TIERS};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::Land;
use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Scene;
use scenes::{Kind, Small};

const SHEETS: Sheets = Sheets {
    size: [800, 450],
    also: Also::LowAndPlain,
    hurried: Hurried::Unseen,
};
const MOST_TIMED: usize = 60;
/// Frames until an idle card runs at full speed.
const WARM: usize = 120;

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

fn play(gpu: &Gpu, scene: Small, quality: Quality, ground: Ground) -> Play<Bared> {
    Play::new(gpu, Bared { scene, ground }, quality, Steps::EachFrame)
}

fn moments(gpu: &Gpu, kind: Kind, quality: Quality, count: usize) -> Vec<Vec<u8>> {
    let small = Small::new(kind);
    let view = kind.view(small.land().expect("land"), SHEETS.aspect());
    let play = play(gpu, small, quality, Ground::Shown);
    SHEETS.moments(gpu, play, view, kind.times(), count)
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
    // The plants are sown with the first frame.
    let warm = [(3, HURRY), (WARM, FRAME)];
    let play = play(gpu, small, quality, ground);
    let frames = gallery::metered(gpu, play, view, size, &warm, MOST_TIMED);
    let (all, [shade]) = gallery::medians(&frames, ["shade"]);
    let tally = |of: fn(&Spent) -> u64| frames.last().map_or(0, of);
    Timed {
        all,
        shade,
        triangles: tally(|spent| spent.tally.triangles),
        draws: tally(|spent| spent.tally.draws),
    }
}

fn cost(size: [u32; 2]) {
    let gpu = gallery::card(size, MOST_TIMED, "");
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
    gallery::run("land", cost, |gpu, folder, only| {
        let kinds = Kind::ALL.map(|kind| (kind.name(), kind));
        SHEETS.save(folder, only, &kinds, |kind, quality, count| {
            moments(gpu, kind, quality, count)
        });
    });
}
