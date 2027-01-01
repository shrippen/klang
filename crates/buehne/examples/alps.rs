//! One song's ride through the alps (`ride::alps`).
//!
//!   cargo run --release -p klang-buehne --example alps -- <song.yaml> pictures <folder>
//!   cargo run --release -p klang-buehne --example alps -- <song.yaml> at <folder> <second>...
//!   cargo run --release -p klang-buehne --example alps -- <song.yaml> video <file.mp4> [audio]
//!   cargo run --release -p klang-buehne --example alps -- <song.yaml> wildest
//!
//! `FROM` and `SECS` cut the film to a stretch, `FRAMES` says how many `cost` measures.
//!   cargo run --release -p klang-buehne --example alps -- <song.yaml> cost [width height]
//!
//! The file holds `loud` (ten values a second, 0..1), `bars` (seconds) and `energy` (0..1);
//! `pictures` writes one of each event from the seat and one from outside. `TILT` (0..1)
//! says how much of the way's lean the window shows, `WILD` (0..1) how wild the ride is.
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "shared/small.rs"]
mod small;

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use glam::Quat;
use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::alps::{Alps, Camera};
use klang_buehne::route::{Course, End, Event, Kind, Leg, plan};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::View;
use small::{canvas, sheet};

const FILM: [u32; 2] = [1920, 1080];
/// The land is waited for in pictures this small: they ask for the same of it.
const PEEK: [u32; 2] = [64, 36];
/// Between two of them: the cores are the land's.
const PAUSE: Duration = Duration::from_millis(5);
const RATE: u32 = 60;
const MEASURED: usize = 2400;
const TILT: f32 = 0.4;
/// Milliseconds no frame should take.
const LATE: f32 = 12.0;
const SEED: u64 = 1;
/// Seconds of the wildest stretch.
const WINDOW: f32 = 20.0;
/// How wild the ride is, whatever the song says (`WILD`).
const WILD: f32 = 0.8;

#[derive(serde::Deserialize)]
struct Song {
    loud: Vec<f32>,
    #[serde(default)]
    bars: Vec<f64>,
    energy: f32,
}

/// The number of the variable `name`, or `other`.
fn setting(name: &str, other: f32) -> f32 {
    let told = std::env::var(name).ok().and_then(|t| t.parse().ok());
    told.unwrap_or(other)
}

fn load(file: &str) -> Course {
    let text = std::fs::read_to_string(file).expect("the song's file");
    let song: Song = serde_norway::from_str(&text).expect("loud, bars, energy");
    Course {
        loud: song.loud,
        bars: song.bars,
        energy: song.energy,
    }
}

/// What the ear would hear of the song at `t`.
struct Feed {
    course: Course,
    most: f32,
}

impl Feed {
    fn new(course: &Course) -> Self {
        let most = course.loud.iter().copied().fold(1e-6, f32::max);
        Self {
            course: course.clone(),
            most,
        }
    }

    fn heard(&self, t: f32) -> Heard {
        let at = (t * 10.0) as usize;
        let level = self.course.loud.get(at).copied().unwrap_or(0.0) / self.most;
        let level = level.sqrt();
        let bars = &self.course.bars;
        let i = bars.partition_point(|b| *b <= f64::from(t)).max(1) - 1;
        let beats = (i as i32) * 4;
        Heard {
            level,
            low: level,
            mid: level * 0.7,
            high: level * 0.5,
            beats,
            bands: [level * 0.6; BANDS],
            running: true,
        }
    }
}

struct Ride {
    alps: Alps,
    stage: Stage,
    ear: Ear,
    feed: Feed,
    setting: Setting,
    t: f32,
}

impl Ride {
    fn new(gpu: &Gpu, course: &Course, leg: Leg) -> Self {
        let mut alps = Alps::new(leg, setting("TILT", TILT));
        let mut ear = Ear::default();
        let feed = Feed::new(course);
        ear.hear(&feed.heard(0.0), 0.0);
        let setting = alps.step(0.0, &ear.sound);
        let stage = Stage::new(gpu, &alps, Quality::HIGH);
        let stage = stage.unwrap_or_else(|why| panic!("{why}"));
        Self {
            alps,
            stage,
            ear,
            feed,
            setting,
            t: 0.0,
        }
    }

    /// Goes on to `t` seconds.
    fn go(&mut self, t: f32) {
        let seconds = (t - self.t).max(0.0);
        self.t = t;
        self.ear.hear(&self.feed.heard(t), seconds);
        self.setting = self.alps.step(seconds, &self.ear.sound);
    }

    fn picture(&mut self, gpu: &Gpu, size: [u32; 2]) -> Vec<u8> {
        let view = self.alps.view(size[0] as f32 / size[1] as f32);
        self.seen(gpu, size, view)
    }

    fn seen(&mut self, gpu: &Gpu, size: [u32; 2], view: View) -> Vec<u8> {
        let now = Now {
            props: self.alps.props(),
            setting: &self.setting,
            sound: &self.ear.sound,
            time: self.t,
        };
        still(gpu, &mut self.stage, &[view], size, &now)
            .expect("a picture")
            .remove(0)
    }

    /// Draws until all in sight is there.
    fn settle(&mut self, gpu: &Gpu) {
        // Up into the sky, without the sun's shadows: what is awaited is the same there,
        // and next to nothing is drawn.
        let mut view = self.alps.view(1.0);
        view.turned = Quat::from_rotation_x(FRAC_PI_2);
        let sun = std::mem::take(&mut self.setting.sun.colour);
        loop {
            self.seen(gpu, PEEK, view);
            if self.alps.land().is_some_and(|l| l.complete()) {
                break;
            }
            std::thread::sleep(PAUSE);
        }
        self.setting.sun.colour = sun;
    }

    fn shot(&mut self, gpu: &Gpu, t: f32, camera: Camera, path: &Path) {
        self.alps.camera(camera);
        self.go_to(t);
        let begun = Instant::now();
        self.settle(gpu);
        let land = begun.elapsed().as_secs_f32();
        let picture = self.picture(gpu, FILM);
        println!(
            "land {land:.1} s, picture {:.1} s",
            begun.elapsed().as_secs_f32() - land
        );
        sheet(path, FILM, 1, &[picture]);
    }

    /// A jump to `t`, forth or back.
    fn go_to(&mut self, t: f32) {
        self.alps.seek(t);
        self.t = t;
        self.ear.hear(&self.feed.heard(t), 1.0);
        self.setting = self.alps.step(0.0, &self.ear.sound);
    }
}

fn name(kind: &Kind) -> &'static str {
    match kind {
        Kind::Gorge => "schlucht",
        Kind::Turn { .. } => "kehre",
        Kind::Plateau => "hochebene",
        Kind::Leap => "sprung",
        Kind::Lookout => "ausblick",
        Kind::Tunnel => "tunnel",
        Kind::Bridge => "bruecke",
    }
}

fn pictures(gpu: &Gpu, ride: &mut Ride, events: &[Event], folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    let mut seen = Vec::new();
    for event in events {
        let name = name(&event.kind);
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        let share = if name == "tunnel" { 0.45 } else { 0.55 };
        let t = (event.from + (event.to - event.from) * share) as f32;
        for (camera, view) in [(Camera::Seat, "abteil"), (Camera::Outside, "aussen")] {
            ride.shot(gpu, t, camera, &folder.join(format!("{name}-{view}.png")));
        }
        println!("{name}: {t:.1} s");
        if name == "tunnel" {
            // Into the light: the moment of leaving it.
            let path = folder.join("tunnel-licht.png");
            ride.shot(gpu, event.to as f32 + 1.0, Camera::Seat, &path);
        }
    }
}

fn video(gpu: &Gpu, ride: &mut Ride, file: &str, audio: Option<&str>) {
    let from = setting("FROM", 0.0);
    let seconds = setting("SECS", ride.alps.seconds() - from);
    let frames = (seconds * RATE as f32) as u32;
    let mut encode = Command::new("ffmpeg");
    encode
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-s", "1920x1080", "-r", "60", "-i", "-"]);
    if let Some(audio) = audio {
        encode.args([
            "-ss",
            &from.to_string(),
            "-i",
            audio,
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
        ]);
    }
    encode
        .args(["-c:v", "libx264", "-preset", "slow", "-crf", "28"])
        .args(["-maxrate", "2M", "-bufsize", "6M", "-pix_fmt", "yuv420p"])
        .args(["-shortest", "-movflags", "+faststart", file])
        .stdin(Stdio::piped());
    let mut encoder = encode.spawn().expect("ffmpeg");
    let mut pipe = encoder.stdin.take().expect("its input");
    ride.go_to(from);
    ride.settle(gpu);
    for i in 0..frames {
        ride.go(from + i as f32 / RATE as f32);
        // No picture with land missing: wait for the threads.
        let mut picture = ride.picture(gpu, FILM);
        if !ride.alps.land().is_some_and(|l| l.complete()) {
            ride.settle(gpu);
            picture = ride.picture(gpu, FILM);
        }
        if pipe.write_all(&picture).is_err() {
            break;
        }
    }
    drop(pipe);
    let status = encoder.wait();
    println!("{frames} frames: {status:?}");
}

fn report(name: &str, mut all: Vec<f32>) {
    all.sort_by(f32::total_cmp);
    let at = |share: f32| all[((all.len() - 1) as f32 * share) as usize];
    println!(
        "{name:<8} median {:6.2}  p95 {:6.2}  p99 {:6.2}  most {:6.2}",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    );
}

/// The frames of `MEASURED` at 60 a second, spread over the song's most eventful parts.
fn cost(gpu: &Gpu, ride: &mut Ride, size: [u32; 2], from: f32) {
    ride.go_to(from);
    ride.settle(gpu);
    let target = canvas(gpu, size);
    ride.stage.meter(gpu);
    let (mut card, mut host) = (Vec::new(), Vec::new());
    let mut passes: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
    let mut triangles = 0;
    // Host milliseconds of the frames in which the origin moved.
    let mut moves = Vec::new();
    let mut next = Instant::now();
    let measured = setting("FRAMES", MEASURED as f32) as usize;
    for i in 0..measured {
        let begun = Instant::now();
        let origin = ride.alps.origin();
        ride.go(from + i as f32 / RATE as f32);
        let view = ride.alps.view(size[0] as f32 / size[1] as f32);
        let now = Now {
            props: ride.alps.props(),
            setting: &ride.setting,
            sound: &ride.ear.sound,
            time: ride.t,
        };
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let shot = Shot {
            view,
            target: &target,
            size,
        };
        ride.stage.draw(gpu, &mut orders, &[shot], &now);
        gpu.queue.submit([orders.finish()]);
        ride.stage.sent(gpu);
        host.push(begun.elapsed().as_secs_f32() * 1e3);
        if ride.alps.origin() != origin {
            moves.push((i, host[i].round() as i32));
        }
        let frame = ride.stage.spent(gpu);
        let mut named: BTreeMap<&str, f32> = BTreeMap::new();
        for (name, ms) in &frame.passes {
            *named.entry(name).or_default() += ms;
        }
        for (name, ms) in named {
            passes.entry(name).or_default().push(ms);
        }
        card.push(frame.card_ms.unwrap_or(0.0));
        triangles += frame.tally.triangles;
        next += Duration::from_secs_f32(1.0 / RATE as f32);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let late: Vec<(usize, i32)> = card
        .iter()
        .enumerate()
        .filter(|&(_, &ms)| ms > LATE)
        .map(|(i, &ms)| (i, ms.round() as i32))
        .collect();
    println!(
        "from {from} s, {measured} frames; over {LATE} ms: {} (frame, ms) {late:?}",
        late.len()
    );
    println!("origin moved (frame, host ms): {moves:?}");
    report("card ms", card);
    report("host ms", host);
    for (name, all) in passes {
        report(name, all);
    }
    println!("triangles a frame: {}", triangles / measured as u64);
}

/// Where the `window` seconds with the most lean and slope begin.
fn wildest(leg: &Leg, window: f32) -> f32 {
    let lean = |t: f32| {
        let now = leg.at(f64::from(t));
        now.bank.abs() + now.pitch.abs()
    };
    let sum = |from: f32| -> f32 {
        (0..window as u32 * 10)
            .map(|i| lean(from + i as f32 / 10.0))
            .sum()
    };
    let starts = 0..(leg.seconds() as f32 - window) as u32;
    let best = starts.max_by(|&a, &b| sum(a as f32).total_cmp(&sum(b as f32)));
    best.unwrap_or(0) as f32
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let [song, what, rest @ ..] = &words[..] else {
        return println!("alps <song.yaml> pictures|at|video|cost ...");
    };
    let mut course = load(song);
    course.energy = setting("WILD", WILD);
    let leg = plan(&course, &End::start(0.0), SEED);
    let events = leg.events().to_vec();
    let events_leg = leg.clone();
    for e in &events {
        println!("{} {:.1}..{:.1}", name(&e.kind), e.from, e.to);
    }
    let gpu = if *what == "cost" {
        Gpu::own_metered()
    } else {
        Gpu::own()
    };
    let gpu = gpu.expect("a Vulkan driver");
    let mut ride = Ride::new(&gpu, &course, leg);
    match (*what, rest) {
        ("wildest", []) => println!("{:.0}", wildest(&events_leg, WINDOW)),
        ("pictures", [folder]) => pictures(&gpu, &mut ride, &events, Path::new(folder)),
        ("at", [folder, times @ ..]) => {
            std::fs::create_dir_all(folder).expect("a folder");
            for t in times {
                // `s30`: from the seat only.
                let both = !t.starts_with('s');
                let t: f32 = t.trim_start_matches('s').parse().expect("a second");
                for (camera, view) in [(Camera::Seat, "abteil"), (Camera::Outside, "aussen")] {
                    if camera == Camera::Outside && !both {
                        continue;
                    }
                    let path = Path::new(folder).join(format!("{t:05.1}-{view}.png"));
                    ride.shot(&gpu, t, camera, &path);
                }
            }
        }
        ("video", [file, audio @ ..]) => video(&gpu, &mut ride, file, audio.first().copied()),
        ("cost", size) => {
            let size = match size {
                [w, h] => [w.parse().expect("width"), h.parse().expect("height")],
                _ => [3840, 2160],
            };
            println!("Card: {}, {} {size:?}", gpu.name, gpu.driver);
            for from in [20.0, 90.0, 160.0] {
                cost(&gpu, &mut ride, size, from);
            }
        }
        _ => println!("alps <song.yaml> pictures|at|video|cost ..."),
    }
}
