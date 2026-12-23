//! Collects the times of a run and prints them as YAML.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Left out at the start: pipelines are built and caches fill.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub enum Part {
    /// From one shown frame to the next.
    Frame,
    /// Rust's work on the render thread: values, commands, submit; copied: also the wait
    /// for the card and the copy into Qt's picture.
    Draw,
    /// The card's work for our passes.
    Card,
}

const PARTS: [(Part, &str); 3] = [
    (Part::Frame, "frame"),
    (Part::Draw, "draw"),
    (Part::Card, "card"),
];

struct Run {
    card: String,
    begun: Option<Instant>,
    shown: Option<Instant>,
    start_ms: f64,
    size: (u32, u32),
    times: [Vec<f64>; 3],
}

static RUN: Mutex<Run> = Mutex::new(Run {
    card: String::new(),
    begun: None,
    shown: None,
    start_ms: 0.0,
    size: (0, 0),
    times: [const { Vec::new() }; 3],
});

/// A painter is ready on the card `card`; it took `took`.
pub fn ready(card: String, took: Duration) {
    let mut run = RUN.lock().unwrap();
    run.card = card;
    run.start_ms = took.as_secs_f64() * 1e3;
    run.begun = Some(Instant::now());
}

/// The pictures are this large from now on: the screen's scale and the window manager decide.
pub fn sized(size: (u32, u32)) {
    RUN.lock().unwrap().size = size;
}

pub fn add(part: Part, ms: f64) {
    let mut run = RUN.lock().unwrap();
    if run.begun.is_some_and(|begun| begun.elapsed() > SETTLE) {
        run.times[part as usize].push(ms);
    }
}

/// Qt has shown a frame.
#[unsafe(no_mangle)]
extern "C" fn painter_swapped() {
    let now = Instant::now();
    let before = RUN.lock().unwrap().shown.replace(now);
    if let Some(before) = before {
        add(Part::Frame, (now - before).as_secs_f64() * 1e3);
    }
}

/// The time that `share` of the sorted `times` stay under, e.g. 0.5 the median.
fn under(times: &[f64], share: f64) -> f64 {
    times[((times.len() - 1) as f64 * share).round() as usize]
}

pub fn report() {
    let mut run = RUN.lock().unwrap();
    println!("card: {}", run.card);
    println!("drawn: {}x{}", run.size.0, run.size.1);
    println!("start_ms: {:.0}", run.start_ms);
    for (part, name) in PARTS {
        let times = &mut run.times[part as usize];
        if times.is_empty() {
            println!("{name}: none");
            continue;
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{name}: {{count: {}, median_ms: {:.2}, p99_ms: {:.2}, worst_ms: {:.2}}}",
            times.len(),
            under(times, 0.5),
            under(times, 0.99),
            times[times.len() - 1]
        );
    }
}
