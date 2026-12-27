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

#[path = "shared/gallery.rs"]
mod gallery;
#[path = "clouds/scenes.rs"]
mod scenes;
#[path = "shared/small.rs"]
mod small;

use gallery::{Also, HURRY, Hurried, Play, Sheets, Steps, TIERS};
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use scenes::{Kind, Small};

const SHEETS: Sheets = Sheets {
    size: [640, 360],
    also: Also::LowAndPlain,
    hurried: Hurried::Drawn,
};
const MOST_TIMED: usize = 30;

fn play(gpu: &Gpu, kind: Kind, quality: Quality) -> Play<Small> {
    Play::new(gpu, Small::new(kind), quality, Steps::EachFrame)
}

fn moments(gpu: &Gpu, kind: Kind, quality: Quality, count: usize) -> Vec<Vec<u8>> {
    let view = kind.view(SHEETS.aspect());
    SHEETS.moments(gpu, play(gpu, kind, quality), view, kind.times(), count)
}

/// Median milliseconds of a frame of `kind`: all, the clouds' light, march and laying.
fn timed(gpu: &Gpu, kind: Kind, quality: Quality, size: [u32; 2]) -> [f32; 4] {
    let view = kind.view(size[0] as f32 / size[1] as f32);
    // Until something hangs in the air.
    let warm = [(60, HURRY)];
    let play = play(gpu, kind, quality);
    let frames = gallery::metered(gpu, play, view, size, &warm, MOST_TIMED);
    let (all, [light, march, lay]) =
        gallery::medians(&frames, ["cloud light", "cloud march", "cloud lay"]);
    [all, light, march, lay]
}

fn cost(size: [u32; 2]) {
    let gpu = gallery::card(size, MOST_TIMED, "");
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
    gallery::run("clouds", cost, |gpu, folder, only| {
        let kinds = Kind::ALL.map(|kind| (kind.name(), kind));
        SHEETS.save(folder, only, &kinds, |kind, quality, count| {
            moments(gpu, kind, quality, count)
        });
    });
}
