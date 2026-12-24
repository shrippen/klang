//! The table to grab and the ride through a made-up headset (`headset/fake.rs`): both eyes
//! side by side, the lenses' rim hidden, the head moving, two hands taking things.
//!
//!   cargo run --release -p klang-buehne --example headset -- <folder>
//!
//! What a frame takes for two eyes of 2160 by 2160 pixels, per tier, for measuring on a card:
//!
//!   cargo run --release -p klang-buehne --example headset -- cost [side] [frames]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

#[path = "clouds/scenes.rs"]
#[allow(dead_code)]
mod clouds;
#[path = "headset/cost.rs"]
mod cost;
#[path = "headset/fake.rs"]
mod fake;
#[path = "shared/mod.rs"]
mod shared;
#[path = "shared/small.rs"]
mod small;
#[path = "touch/table.rs"]
#[allow(dead_code)]
mod table;
#[path = "water/scenes.rs"]
#[allow(dead_code)]
mod water;

use std::path::Path;

use klang_buehne::glam::{Quat, Vec3, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::hands::{Button, Hand, Hands};
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::scene::Scene;
use klang_buehne::sound::Ear;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use klang_buehne::view::View;
use shared::{LOOKS, Trip};
use table::Table;

/// Pixels of an eye's picture to each side.
const SIZE: [u32; 2] = [720, 720];
const FRAME: f32 = 1.0 / 60.0;
/// How far a player at the table looks down.
const DOWN: f32 = -0.6;
/// Where the passenger of the ride looks besides: name, turned around y, then around x.
const AROUND: [(&str, f32, f32); 5] = [
    ("unten", 0.0, -1.2),
    ("oben", 0.0, 1.2),
    ("hinten", 3.0, -0.2),
    ("links", 1.5, -0.2),
    ("rechts", -1.5, -0.2),
];
/// Where the hands rest.
const PALMS: [Vec3; 2] = [vec3(-0.22, 0.42, 0.5), vec3(0.22, 0.42, 0.5)];
const DIE: Vec3 = vec3(-0.12, 0.07, 0.19);
const RECORD: Vec3 = vec3(0.4, 0.008, 0.17);
const DOLL: Vec3 = vec3(0.06, 0.2, -0.05);

/// What a hand does from a second on: what it points at, how far it has gone from rest, and
/// its trigger.
type Cue = (f32, Vec3, Vec3, Button);

const fn cue(at: f32, aim: Vec3, moved: Vec3, button: Button) -> Cue {
    (at, aim, moved, button)
}

const NONE: Vec3 = Vec3::ZERO;
const SCRIPT: [&[Cue]; 2] = [
    &[
        cue(0.0, DIE, NONE, Button::Up),
        cue(1.0, DIE, NONE, Button::Down),
        cue(2.0, DIE, vec3(-0.08, 0.2, 0.0), Button::Down),
        cue(2.6, DOLL, NONE, Button::Up),
        cue(3.4, DOLL, NONE, Button::Down),
        cue(4.4, DOLL, vec3(0.05, 0.12, 0.05), Button::Down),
    ],
    &[
        cue(0.0, RECORD, NONE, Button::Up),
        cue(1.0, RECORD, NONE, Button::Down),
        cue(2.0, RECORD, vec3(0.0, 0.18, -0.05), Button::Down),
        cue(3.0, RECORD, vec3(-0.15, 0.2, 0.0), Button::Down),
        cue(3.6, RECORD, vec3(-0.15, 0.2, 0.0), Button::Up),
    ],
];
/// Seconds at which a picture is taken.
const TAKEN: [(f32, &str); 5] = [
    (0.8, "1-pointing"),
    (2.2, "2-both-lifted"),
    (3.0, "3-moved"),
    (3.75, "4-record-falls"),
    (4.6, "5-figure-held"),
];

/// Hand `side` as the script has it at `time`, gliding from cue to cue.
fn hand(side: usize, time: f32) -> Hand {
    let cues = SCRIPT[side];
    let next = cues.iter().position(|c| c.0 > time).unwrap_or(cues.len());
    let (from, now) = (cues[next.saturating_sub(2)], cues[next - 1]);
    let share = ((time - now.0) / 0.4).clamp(0.0, 1.0);
    let soft = share * share * (3.0 - 2.0 * share);
    let at = PALMS[side] + from.2.lerp(now.2, soft);
    // The wrist turns towards a new aim; while it carries it holds still.
    let aim = if now.3 == Button::Down {
        now.1
    } else {
        from.1.lerp(now.1, soft)
    };
    Hand {
        at,
        turned: Quat::from_rotation_arc(Vec3::NEG_Z, (aim - PALMS[side]).normalize()),
        trigger: now.3,
        grip: Button::Up,
    }
}

/// Both eyes side by side into `folder/name.png`.
fn save(gpu: &Gpu, stage: &mut Stage, eyes: [View; 2], now: &Now, path: &Path) {
    for (i, eye) in eyes.iter().enumerate() {
        stage.hide(gpu, i, eye.lens, &fake::hidden(eye.lens));
    }
    let pictures = still(gpu, stage, &eyes, SIZE, now).expect("pictures");
    small::sheet(path, SIZE, 2, &pictures);
}

fn grabbing(gpu: &Gpu, folder: &Path) {
    let mut table = Table::new();
    let mut stage = Stage::new(gpu, &table, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    Table::pictures(&mut stage);
    let seat = View {
        at: vec3(0.0, 0.7, 0.72),
        turned: Quat::IDENTITY,
        lens: fake::lenses()[0],
    };
    let (mut hands, mut ear) = (Hands::default(), Ear::default());
    let mut taken = TAKEN.iter().peekable();
    let mut time = 0.0;
    while let Some(&&(at, name)) = taken.peek() {
        time += FRAME;
        ear.hear(&small::heard(time), FRAME);
        let now_at = [0, 1].map(|side| Some(hand(side, time)));
        let touches = hands.step(now_at, table.picker(), Table::role, FRAME);
        table.grabbed(&now_at, &touches);
        let setting = table.step(FRAME, &ear.sound);
        if time < at {
            continue;
        }
        taken.next();
        let (head, turned) = fake::head(time);
        let eyes = fake::eyes(&seat, head, turned * Quat::from_rotation_x(DOWN));
        let now = Now {
            props: table.props(),
            setting: &setting,
            sound: &ear.sound,
            time,
        };
        let path = folder.join(format!("table-{name}.png"));
        save(gpu, &mut stage, eyes, &now, &path);
    }
}

/// Each look at the ride, the head somewhere else on every one.
fn riding(gpu: &Gpu, folder: &Path) {
    let mut stage =
        Stage::new(gpu, &Ride::default(), Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut trip = Trip::new(&mut stage);
    for (i, look) in LOOKS.iter().enumerate() {
        let setting = trip.to(&mut stage, look.1);
        let (head, turned) = fake::head(i as f32 * 2.3);
        let now = Now {
            props: trip.ride.props(),
            setting: &setting,
            sound: &trip.ear.sound,
            time: trip.ride.time(),
        };
        let eyes = fake::eyes(&Ride::seat(), head, turned);
        let path = folder.join(format!("ride-{}.png", look.0));
        save(gpu, &mut stage, eyes, &now, &path);
    }
    looking_around(gpu, folder, &mut stage, &mut trip);
}

/// The room around the seat, as the ride ends.
fn looking_around(gpu: &Gpu, folder: &Path, stage: &mut Stage, trip: &mut Trip) {
    let setting = trip.frame(stage);
    let now = Now {
        props: trip.ride.props(),
        setting: &setting,
        sound: &trip.ear.sound,
        time: trip.ride.time(),
    };
    for (name, round, up) in AROUND {
        let turned = Quat::from_rotation_y(round) * Quat::from_rotation_x(up);
        let eyes = fake::eyes(&Ride::seat(), Vec3::ZERO, turned);
        let path = folder.join(format!("ride-around-{name}.png"));
        save(gpu, stage, eyes, &now, &path);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().expect("a folder, or cost");
    if first == "cost" {
        let number = |i: usize, or: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
        cost::run(number(1, 2160), number(2, 60).max(1));
        return;
    }
    let folder = Path::new(first);
    std::fs::create_dir_all(folder).expect("a folder");
    let gpu = Gpu::own().expect("a Vulkan driver");
    grabbing(&gpu, folder);
    riding(&gpu, folder);
}
