//! Measures every look at the ride in every tier, without a window: what a frame is made of,
//! and how long card and CPU take for it, against the 5 ms target.
//!
//!   cargo run --release -p klang-buehne --example cost -- [width height]
//!
//! Every look is ridden to anew and timed while its song goes on; the row `wechsel` is the
//! ride from the mine to the hole, with both worlds in sight.
//!
//! `--frames n` sets the frames timed per look (at most 150). `--tier high` measures one tier
//! only, `--brief` prints "look tier card-ms step-ms draw-ms card-95-ms" lines of the looks
//! and of the ride between two (`crates/buehne/tools/compare.sh`).
// A program that prints.
#![allow(clippy::print_stdout)]

mod shared;

use std::collections::BTreeMap;
use std::time::Instant;

use klang_buehne::meter::Spent;
use klang_buehne::quality::Quality;
use klang_buehne::scene::Setting;
use klang_buehne::stage::Stage;
use shared::{Bench, LOOKS, MOST_FRAMES, TIERS, Trip};

/// Milliseconds a frame may take the card.
const TARGET_MS: f32 = 5.0;
const FRAMES: usize = 120;
/// The row of a ride from one world to another, and a second at which both are in sight.
const LEAVING: (&str, f32) = ("wechsel", 76.0);
const PASSES: [&str; 5] = ["shade", "scene", "corners", "glow", "develop"];

struct Args {
    size: [u32; 2],
    frames: usize,
    tier: Option<String>,
    brief: bool,
}

/// How a trip gets to the next frame measured.
type Onward = fn(&mut Trip, &mut Stage) -> Setting;

/// Median and the value 95 of 100 stay below.
#[derive(Clone, Copy, Default)]
struct Times {
    median: f32,
    high: f32,
}

struct Row {
    look: &'static str,
    tier: &'static str,
    card: Times,
    step: Times,
    draw: Times,
    passes: [f32; PASSES.len()],
    counts: BTreeMap<String, u64>,
}

fn args() -> Args {
    let mut args = Args {
        size: [960, 540],
        frames: FRAMES,
        tier: None,
        brief: false,
    };
    let mut sizes = Vec::new();
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--brief" => args.brief = true,
            "--tier" => args.tier = words.next(),
            "--frames" => {
                let n = words.next().and_then(|n| n.parse::<usize>().ok());
                args.frames = n.expect("a number of frames").clamp(1, MOST_FRAMES);
            }
            number => sizes.push(number.parse().expect("width and height")),
        }
    }
    if let [width, height] = sizes[..] {
        args.size = [width, height];
    }
    args
}

fn times(mut all: Vec<f32>) -> Times {
    all.sort_by(f32::total_cmp);
    let at = |share: f32| all[((all.len() - 1) as f32 * share).round() as usize];
    Times {
        median: at(0.5),
        high: at(0.95),
    }
}

/// The looks of one tier, and the ride between two.
fn measure(tier: &'static str, quality: Quality, args: &Args, rows: &mut Vec<Row>) {
    let mut bench = Bench::new(args.size, quality);
    let looks = LOOKS.map(|(look, at, _)| (look, at, Trip::stay as Onward));
    let leaving = (LEAVING.0, LEAVING.1, Trip::frame as Onward);
    for (look, at, onward) in looks.into_iter().chain([leaving]) {
        let mut trip = Trip::new(&mut bench.stage);
        let setting = trip.to(&mut bench.stage, at);
        bench
            .canvas
            .draw(&bench.gpu, &mut bench.stage, &trip, &setting);
        let spent = bench.stage.spent(&bench.gpu);
        let counts = bench.counts(&spent);

        let (mut card, mut step, mut draw) = (Vec::new(), Vec::new(), Vec::new());
        let mut passes = vec![Vec::new(); PASSES.len()];
        for _ in 0..args.frames {
            let start = Instant::now();
            let setting = onward(&mut trip, &mut bench.stage);
            step.push(start.elapsed().as_secs_f32() * 1e3);

            let sent = Instant::now();
            draw.push(
                bench
                    .canvas
                    .draw(&bench.gpu, &mut bench.stage, &trip, &setting),
            );
            let spent: Spent = bench.stage.spent(&bench.gpu);
            // A card without a clock: from sending to done, the CPU's share included.
            card.push(spent.card_ms.unwrap_or(sent.elapsed().as_secs_f32() * 1e3));
            for (all, name) in passes.iter_mut().zip(PASSES) {
                let of_name = spent.passes.iter().filter(|(n, _)| *n == name);
                all.push(of_name.fold(0.0, |sum, (_, ms)| sum + ms));
            }
        }
        let mut medians = [0.0; PASSES.len()];
        for (to, all) in medians.iter_mut().zip(passes) {
            *to = times(all).median;
        }
        rows.push(Row {
            look,
            tier,
            card: times(card),
            step: times(step),
            draw: times(draw),
            passes: medians,
            counts,
        });
    }
}

fn print_times(rows: &[Row]) {
    println!("\nMilliseconds a frame: median / 95 %; passes: median. ! above {TARGET_MS} ms.");
    print!("{:<10} {:<7} {:>17}  ", "look", "tier", "card");
    for name in PASSES {
        print!("{name:>8}");
    }
    println!("  {:>13} {:>13}", "cpu step", "cpu draw");
    for row in rows {
        let mark = if row.card.high > TARGET_MS { "!" } else { " " };
        let Times { median, high } = row.card;
        print!(
            "{:<10} {:<7} {median:>7.2} / {high:>7.2}{mark} ",
            row.look, row.tier
        );
        for ms in row.passes {
            print!("{ms:>8.2}");
        }
        let pair = |t: Times| format!("{:.2}/{:.2}", t.median, t.high);
        println!("  {:>13} {:>13}", pair(row.step), pair(row.draw));
    }
}

fn print_counts(rows: &[Row]) {
    println!("\nCounts of one frame (runs: of the shaders; MB: of textures and buffers).");
    let names = [
        ("draws", "draws", 1.0),
        ("triangles", "triangles", 1.0),
        ("copies", "copies", 1.0),
        ("lamps", "lamps", 1.0),
        ("vertex_runs", "vertex runs", 1.0),
        ("fragment_runs", "fragment runs", 1.0),
        ("texture_bytes", "texture MB", 1e6),
        ("buffer_bytes", "buffer MB", 1e6),
    ];
    print!("{:<10} {:<7}", "look", "tier");
    for (_, head, _) in names {
        print!("{head:>15}");
    }
    println!();
    for row in rows {
        print!("{:<10} {:<7}", row.look, row.tier);
        for (name, _, unit) in names {
            match row.counts.get(name) {
                Some(&v) if unit > 1.0 => print!("{:>15.1}", v as f64 / unit),
                Some(&v) => print!("{v:>15}"),
                None => print!("{:>15}", "-"),
            }
        }
        println!();
    }
}

fn main() {
    let args = args();
    let gpu = klang_buehne::gpu::Gpu::own().expect("a Vulkan driver");
    if !args.brief {
        let [width, height] = args.size;
        println!("Card:   {}", gpu.name);
        println!("Driver: {}", gpu.driver);
        println!(
            "Size:   {width}x{height}, {} frames a look, target {TARGET_MS} ms",
            args.frames
        );
    }
    drop(gpu);

    let mut rows = Vec::new();
    let wanted = |name: &str| args.tier.as_deref().is_none_or(|t| t == name);
    for (tier, quality) in TIERS.into_iter().filter(|(name, _)| wanted(name)) {
        measure(tier, quality, &args, &mut rows);
    }
    if args.brief {
        for r in &rows {
            // The 95 % value comes last: a line without it still reads the same.
            println!(
                "{} {} {:.4} {:.4} {:.4} {:.4}",
                r.look, r.tier, r.card.median, r.step.median, r.draw.median, r.card.high
            );
        }
        return;
    }
    print_times(&rows);
    print_counts(&rows);
}
