//! What the ride's looks are made of may not grow unnoticed: `cost.yaml` holds the counts of
//! every look and tier, and a value more than 3 % above it fails. After a change that is
//! meant to cost more, write it anew and say why in the PR:
//!
//!   KLANG_COST=write cargo test -p klang-buehne --test cost
// A test that says what it did not compare.
#![allow(clippy::print_stderr)]

mod common;
#[path = "../examples/shared/mod.rs"]
mod shared;

use std::collections::BTreeMap;
use std::path::PathBuf;

use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::stage::Stage;
use serde::{Deserialize, Serialize};
use shared::{Bench, LOOKS, MOST_FRAMES, TIERS, Trip};

const SIZE: [u32; 2] = [320, 180];
/// The share a value may rise by.
const LEEWAY: f64 = 0.03;
/// Values that another driver may count differently.
const OF_DRIVER: [&str; 4] = [
    "vertex_runs",
    "fragment_runs",
    "texture_bytes",
    "buffer_bytes",
];

#[derive(Serialize, Deserialize)]
struct Ledger {
    driver: String,
    size: [u32; 2],
    /// Counts by "look/tier", then by name.
    looks: BTreeMap<String, BTreeMap<String, u64>>,
}

fn today() -> Ledger {
    let mut looks = BTreeMap::new();
    let mut driver = String::new();
    for (tier, quality) in TIERS {
        let mut bench = Bench::new(SIZE, quality);
        driver = format!("{}; {}", bench.gpu.name, bench.gpu.driver);
        let mut trip = Trip::new(&mut bench.stage);
        for look in LOOKS {
            let setting = trip.to(&mut bench.stage, look.1);
            bench
                .canvas
                .draw(&bench.gpu, &mut bench.stage, &trip, &setting);
            let spent = bench.stage.spent(&bench.gpu);
            looks.insert(format!("{}/{tier}", look.0), bench.counts(&spent));
        }
    }
    Ledger {
        driver,
        size: SIZE,
        looks,
    }
}

/// What has grown past the leeway, one line each.
fn grown(was: &Ledger, is: &Ledger) -> Vec<String> {
    let same_driver = was.driver == is.driver;
    let mut grown = Vec::new();
    for (look, counts) in &is.looks {
        let Some(before) = was.looks.get(look) else {
            grown.push(format!("{look}: not in cost.yaml"));
            continue;
        };
        for (name, &now) in counts {
            if !same_driver && OF_DRIVER.contains(&name.as_str()) {
                continue;
            }
            let Some(&old) = before.get(name) else {
                grown.push(format!("{look}: {name} not in cost.yaml"));
                continue;
            };
            if now as f64 > old as f64 * (1.0 + LEEWAY) {
                let by = (now as f64 / old.max(1) as f64 - 1.0) * 100.0;
                grown.push(format!(
                    "{look}: {name} rose from {old} to {now} (+{by:.1} %)"
                ));
            }
        }
    }
    grown
}

#[test]
fn no_look_has_grown_dearer() {
    if common::gpu().is_none() {
        return;
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("cost.yaml");
    let is = today();
    if std::env::var("KLANG_COST").is_ok_and(|v| v == "write") {
        let text = serde_norway::to_string(&is).expect("yaml");
        std::fs::write(&path, text).expect("cost.yaml written");
        return;
    }
    let text = std::fs::read_to_string(&path).expect("cost.yaml");
    let was: Ledger = serde_norway::from_str(&text).expect("cost.yaml as written");
    assert_eq!(was.size, is.size, "cost.yaml is of another size");
    if was.driver != is.driver {
        eprintln!(
            "another driver ({}): {OF_DRIVER:?} not compared with {}",
            is.driver, was.driver
        );
    }
    let grown = grown(&was, &is);
    assert!(
        grown.is_empty(),
        "dearer than cost.yaml:\n{}",
        grown.join("\n")
    );
}

/// Looks with a single world all around.
const QUIET: [&str; 5] = ["stadt", "bergwerk", "loch", "kaverne", "kueste"];

/// `examples/cost.rs` times the frames after a look: they show the look's world, whose
/// counts stand beside them, and not the way to the next one.
#[test]
fn a_measured_look_stays_in_its_world() {
    let Some(gpu) = common::gpu() else { return };
    let mut stage =
        Stage::new(&gpu, &Ride::default(), Quality::PLAIN).unwrap_or_else(|why| panic!("{why}"));
    for (name, at, song) in LOOKS.into_iter().filter(|look| QUIET.contains(&look.0)) {
        let mut trip = Trip::new(&mut stage);
        let hidden = trip.to(&mut stage, at).hidden;
        for frame in 0..MOST_FRAMES {
            let setting = trip.stay(&mut stage);
            assert_eq!(
                trip.ride.line.current,
                Some(song),
                "{name}, frame {frame}: the song"
            );
            assert_eq!(setting.hidden, hidden, "{name}, frame {frame}: the worlds");
        }
    }
}
