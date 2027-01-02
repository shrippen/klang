//! A ride over a land that wanders with the eye (`Land::roaming`): a valley between
//! mountains, grass and firs, at 30 metres a second.
//!
//!   cargo run --release -p klang-buehne --example roam -- <folder>
//!
//! writes a few pictures and a film of ten seconds (`ffmpeg`). What its frames cost:
//!
//!   cargo run --release -p klang-buehne --example roam -- cost [width height]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "shared/small.rs"]
mod small;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Quat, Vec2, Vec3, Vec4, vec2, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::land::{Form, Land, Plant, Spot};
use klang_buehne::light::{Sun, kelvin};
use klang_buehne::mesh::hash;
use klang_buehne::props::Props;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};
use small::{canvas, sheet};

const SPEED: f32 = 30.0;
/// Metres seen.
const SIGHT: f32 = 8000.0;
const FILM: [u32; 2] = [1920, 1080];
const FILM_RATE: u32 = 30;
const FILM_FRAMES: u32 = 10 * FILM_RATE;
const MEASURED: usize = 2000;
const RATE: f32 = 60.0;

// ---- the land -------------------------------------------------------------------------------

fn noise(at: Vec2) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |dx: f32, dz: f32| hash((cell.x + dx) * 57.31 + (cell.y + dz) * 113.97);
    let near = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x;
    let far = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x;
    near + (far - near) * f.y
}

fn rise(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Sharp crests, 0..1.
fn ridged(at: Vec2) -> f32 {
    let (mut sum, mut share, mut p, mut carry) = (0.0, 0.5, at, 1.0);
    for _ in 0..7 {
        let crest = 1.0 - (noise(p) * 2.0 - 1.0).abs();
        let crest = crest * crest * carry;
        sum += crest * share;
        carry = (crest * 1.6).min(1.0);
        p = vec2(p.x * 1.7 - p.y * 1.1, p.x * 1.1 + p.y * 1.7) + 9.1;
        share *= 0.5;
    }
    sum
}

/// The way's x where it is at `z`.
fn way(z: f32) -> f32 {
    130.0 * (z / 420.0).sin() + 260.0 * (z / 1700.0).sin()
}

fn height(at: Vec2) -> f32 {
    let side = (at.x - way(at.y)).abs();
    let wall = rise(60.0, 1100.0, side);
    let peaks = ridged(at / 900.0 + 3.0);
    let foot = wall * (60.0 + 780.0 * peaks);
    let lumps = (noise(at / 37.0) - 0.5) * 11.0 * rise(5.0, 60.0, side);
    foot + lumps + (noise(at / 9.0) - 0.5) * 1.2
}

// ---- what grows -----------------------------------------------------------------------------

fn thick(spot: Spot, size: f32, from: f32) -> f32 {
    let n = noise(vec2(spot.at.x, spot.at.z) / size + 11.0);
    rise(from - 0.08, from + 0.08, n)
}

fn grass(s: Spot) -> f32 {
    (1.0 - rise(0.25, 0.4, s.slope)) * (1.0 - rise(120.0, 200.0, s.at.y))
}

fn fir(s: Spot) -> f32 {
    let off = rise(8.0, 20.0, (s.at.x - way(s.at.z)).abs());
    off * thick(s, 90.0, 0.45)
        * (1.0 - rise(0.45, 0.6, s.slope))
        * (1.0 - rise(260.0, 340.0, s.at.y))
}

fn plants() -> Vec<Plant> {
    let plant = |form, apart, tall, reach, colour: [f32; 3], stem: [f32; 3], grows| Plant {
        form,
        apart,
        tall,
        reach,
        colour: Vec3::from_array(colour),
        stem: Vec3::from_array(stem),
        grows,
    };
    let bark = [0.07, 0.045, 0.03];
    let stalk = [0.05, 0.13, 0.025];
    vec![
        plant(
            Form::Grass,
            0.28,
            0.3,
            55.0,
            [0.17, 0.27, 0.05],
            stalk,
            grass,
        ),
        plant(
            Form::Conifer,
            5.5,
            11.0,
            1100.0,
            [0.045, 0.13, 0.07],
            bark,
            fir,
        ),
    ]
}

// ---- the scene ------------------------------------------------------------------------------

struct Ride {
    land: Land,
    props: Props,
}

impl Ride {
    fn new(plants: Vec<Plant>) -> Self {
        Self {
            land: Land::roaming(1.0, SIGHT, height, plants),
            props: Props::default(),
        }
    }
}

impl Scene for Ride {
    fn shader(&self) -> Cow<'static, str> {
        [
            include_str!("land/common.wgsl"),
            include_str!("land/alps.wgsl"),
        ]
        .join("\n")
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn land(&self) -> Option<&Land> {
        Some(&self.land)
    }

    fn step(&mut self, _: f32, _: &Sound) -> Setting {
        let mut own = [Vec4::ZERO; OWN];
        own[0] = Vec4::new(0.0, 0.0, 0.3, 0.2);
        Setting {
            sun: Sun {
                way: vec3(0.85, 0.34, -0.35).normalize(),
                colour: kelvin(3900.0) * 5.2,
                beams: 0.0,
                about: Vec3::ZERO,
                radius: 60.0,
            },
            sky: vec3(0.28, 0.4, 0.66),
            ground: vec3(0.12, 0.11, 0.09),
            lamps: Vec::new(),
            own,
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.25,
            air: Air {
                haze: Haze {
                    colour: vec3(0.62, 0.62, 0.72),
                    density: 0.00018,
                    height: 140.0,
                },
                ..Default::default()
            },
        }
    }
}

/// The eye `gone` metres along the way, `high` metres above the ground: held level over
/// its bumps by the ground's mean about it.
fn eye(gone: f32, high: f32, aspect: f32) -> View {
    let z = -gone;
    let at = vec2(way(z), z);
    let mean = (-6..=6)
        .map(|i| {
            let z = z + i as f32 * 12.0;
            height(vec2(way(z), z))
        })
        .sum::<f32>()
        / 13.0;
    let ahead = vec2(way(z - 60.0), z - 60.0);
    let turn = (at.x - ahead.x).atan2(at.y - ahead.y);
    View {
        at: vec3(at.x, mean + high, at.y),
        turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.06),
        lens: Lens::even(0.82, aspect),
    }
}

// ---- pictures -------------------------------------------------------------------------------

fn frame(gpu: &Gpu, stage: &mut Stage, ride: &mut Ride, view: View, size: [u32; 2]) -> Vec<u8> {
    let sound = Ear::default().sound;
    let mut setting = ride.step(0.0, &sound);
    setting.sun.about = view.at + view.turned * vec3(0.0, 0.0, -30.0);
    let now = Now {
        props: &ride.props,
        setting: &setting,
        sound: &sound,
        time: 0.0,
    };
    still(gpu, stage, &[view], size, &now)
        .expect("a picture")
        .remove(0)
}

/// Draws until all in sight is there; how long that took.
fn settle(gpu: &Gpu, stage: &mut Stage, ride: &mut Ride, view: View, size: [u32; 2]) -> Duration {
    let start = Instant::now();
    loop {
        frame(gpu, stage, ride, view, size);
        if ride.land.complete() {
            return start.elapsed();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn film(gpu: &Gpu, folder: &Path) {
    let frames = folder.join("frames");
    std::fs::create_dir_all(&frames).expect("a folder");
    let mut ride = Ride::new(plants());
    let stage = Stage::new(gpu, &ride, Quality::HIGH);
    let mut stage = stage.unwrap_or_else(|why| panic!("{why}"));
    let aspect = FILM[0] as f32 / FILM[1] as f32;
    let came = settle(gpu, &mut stage, &mut ride, eye(0.0, 7.0, aspect), FILM);
    println!("all in sight after {:.2} s", came.as_secs_f32());

    let mut next = Instant::now();
    for i in 0..FILM_FRAMES {
        let view = eye(i as f32 * SPEED / FILM_RATE as f32, 7.0, aspect);
        let picture = frame(gpu, &mut stage, &mut ride, view, FILM);
        sheet(&frames.join(format!("{i:04}.png")), FILM, 1, &[picture]);
        // No faster than it plays: the threads have the time they would have.
        next += Duration::from_secs_f32(1.0 / FILM_RATE as f32);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }

    for (name, gone, high) in [
        ("start", 0.0, 7.0),
        ("weit", 2500.0, 7.0),
        ("hoch", 900.0, 400.0),
    ] {
        let view = eye(gone, high, aspect);
        settle(gpu, &mut stage, &mut ride, view, FILM);
        let picture = frame(gpu, &mut stage, &mut ride, view, FILM);
        sheet(&folder.join(format!("{name}.png")), FILM, 1, &[picture]);
    }
    // A jump: the first picture after it, before anything has come.
    let view = eye(9000.0, 7.0, aspect);
    let picture = frame(gpu, &mut stage, &mut ride, view, FILM);
    sheet(&folder.join("sprung-sofort.png"), FILM, 1, &[picture]);
    let came = settle(gpu, &mut stage, &mut ride, view, FILM);
    println!("after a jump of 6 km: {:.2} s", came.as_secs_f32());

    let made = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-framerate"])
        .arg(FILM_RATE.to_string())
        .arg("-i")
        .arg(frames.join("%04d.png"))
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20"])
        .arg(folder.join("fahrt.mp4"))
        .status();
    match made {
        Ok(status) if status.success() => {
            std::fs::remove_dir_all(&frames).ok();
        }
        other => println!("ffmpeg: {other:?}; the frames stay in {}", frames.display()),
    }
}

// ---- costs ----------------------------------------------------------------------------------

/// Seconds the land's threads have run, all together.
fn threads_spent() -> f32 {
    /// Clock ticks a second in `/proc`.
    const TICKS: f32 = 100.0;
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        return 0.0;
    };
    tasks
        .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("stat")).ok())
        .filter(|stat| stat.contains("(klang-land)"))
        .map(|stat| {
            let after = stat.rsplit(')').next().unwrap_or("");
            let mut fields = after.split_whitespace().skip(11);
            let mut tick = || fields.next().and_then(|f| f.parse::<f32>().ok());
            (tick().unwrap_or(0.0) + tick().unwrap_or(0.0)) / TICKS
        })
        .sum()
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

/// Whether frames wait for the clock of a display, as a player's do.
#[derive(Clone, Copy, PartialEq)]
enum Pace {
    Display,
    Flat,
}

fn drive(gpu: &Gpu, size: [u32; 2], pace: Pace, grown: Vec<Plant>) {
    let mut ride = Ride::new(grown);
    let stage = Stage::new(gpu, &ride, Quality::HIGH);
    let mut stage = stage.unwrap_or_else(|why| panic!("{why}"));
    let aspect = size[0] as f32 / size[1] as f32;
    let came = settle(gpu, &mut stage, &mut ride, eye(0.0, 7.0, aspect), size);
    let target = canvas(gpu, size);
    stage.meter(gpu);
    let (mut card, mut host) = (Vec::new(), Vec::new());
    let mut passes: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
    let (mut triangles, mut incomplete) = (0, 0);
    let spent = threads_spent();
    let start = Instant::now();
    let mut next = start;
    for i in 0..MEASURED {
        let view = eye(i as f32 * SPEED / RATE, 7.0, aspect);
        let sound = Ear::default().sound;
        let mut setting = ride.step(0.0, &sound);
        setting.sun.about = view.at + view.turned * vec3(0.0, 0.0, -30.0);
        let now = Now {
            props: &ride.props,
            setting: &setting,
            sound: &sound,
            time: i as f32 / RATE,
        };
        let begun = Instant::now();
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let shot = Shot {
            view,
            target: &target,
            size,
        };
        stage.draw(gpu, &mut orders, &[shot], &now);
        gpu.queue.submit([orders.finish()]);
        stage.sent(gpu);
        host.push(begun.elapsed().as_secs_f32() * 1e3);
        let frame = stage.spent(gpu);
        let mut named: BTreeMap<&str, f32> = BTreeMap::new();
        for (name, ms) in &frame.passes {
            *named.entry(name).or_default() += ms;
        }
        for (name, ms) in named {
            passes.entry(name).or_default().push(ms);
        }
        card.push(frame.card_ms.unwrap_or(0.0));
        triangles += frame.tally.triangles;
        incomplete += u32::from(!ride.land.complete());
        if pace == Pace::Display {
            next += Duration::from_secs_f32(1.0 / RATE);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }
    let seconds = start.elapsed().as_secs_f32();
    let load = (threads_spent() - spent) / seconds;
    println!(
        "{MEASURED} frames in {seconds:.1} s ({}), first complete after {:.2} s",
        if pace == Pace::Display {
            "paced to 60 Hz"
        } else {
            "as fast as they go"
        },
        came.as_secs_f32()
    );
    let worst = card.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
    println!("slowest frame on the card: {:?}", worst.map(|w| w.0));
    report("card ms", card);
    report("host ms", host);
    for (name, all) in passes {
        report(name, all);
    }
    println!(
        "threads: {:.0} % of a core; triangles a frame: {}; frames waiting for something: {incomplete}",
        load * 100.0,
        triangles / MEASURED as u64
    );
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let number = |n: &str| n.parse().expect("width and height");
    let size = match words[..] {
        ["cost"] => [3840, 2160],
        ["cost", width, height] => [number(width), number(height)],
        [folder] => return film(&Gpu::own().expect("a Vulkan driver"), Path::new(folder)),
        _ => return println!("roam <folder> | roam cost [width height]"),
    };
    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    println!("Card: {}, {} {}x{}", gpu.name, gpu.driver, size[0], size[1]);
    drive(&gpu, size, Pace::Display, plants());
    drive(&gpu, size, Pace::Flat, plants());
    println!("without plants:");
    drive(&gpu, size, Pace::Flat, Vec::new());
}
