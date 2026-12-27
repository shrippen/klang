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

#[path = "shared/gallery.rs"]
mod gallery;
#[path = "swarm/scenes.rs"]
mod scenes;
#[path = "shared/small.rs"]
mod small;

use gallery::{Also, HURRY, Hurried, Play, Sheets, Steps};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use scenes::{Kind, Small};

const SHEETS: Sheets = Sheets {
    size: [640, 360],
    also: Also::Nothing,
    hurried: Hurried::Drawn,
};
const MOST_TIMED: usize = 40;
const COUNTS: [u32; 3] = [0, 10_000, 100_000];

fn play(gpu: &Gpu, scene: Small, quality: Quality) -> Play<Small> {
    Play::new(gpu, scene, quality, Steps::Once)
}

fn moments(gpu: &Gpu, kind: Kind, quality: Quality, count: usize) -> Vec<Vec<u8>> {
    let view = kind.view(SHEETS.aspect());
    let play = play(gpu, Small::new(kind), quality);
    SHEETS.moments(gpu, play, view, kind.times(), count)
}

/// Median milliseconds of a frame of `kind` with `count` particles: all, stepping, drawing
/// light (stuff is drawn within the scene's pass).
fn timed(gpu: &Gpu, kind: Kind, count: u32, size: [u32; 2]) -> [f32; 4] {
    let view = kind.view(size[0] as f32 / size[1] as f32);
    // Until all are born.
    let warm = [(90, HURRY)];
    let play = play(gpu, Small::crowded(kind, count), Quality::HIGH);
    let frames = gallery::metered(gpu, play, view, size, &warm, MOST_TIMED);
    let (all, [step, light, scene]) = gallery::medians(&frames, ["herd", "swarm", "scene"]);
    [all, step, light, scene]
}

fn cost(size: [u32; 2]) {
    let gpu = gallery::card(size, MOST_TIMED, "HIGH, ");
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
    gallery::run("swarm", cost, |gpu, folder, only| {
        let kinds = Kind::ALL.map(|kind| (kind.name(), kind));
        SHEETS.save(folder, only, &kinds, |kind, quality, count| {
            moments(gpu, kind, quality, count)
        });
    });
}
