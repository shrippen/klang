//! Two small scenes, one after the other: a contact sheet of the change, the camera gliding
//! along, and what loading and changing cost.
//!
//!   cargo run --release -p klang-buehne --example change -- <folder>
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

use std::borrow::Cow;
use std::f32::consts::TAU;
use std::path::Path;
use std::time::Instant;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::glide::Glide;
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, hash};
use klang_buehne::props::{Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{Ear, Sound};
use klang_buehne::stage::{Change, Loader, Now, Stage, Way};
use klang_buehne::still::{still, still_changing};
use klang_buehne::view::{Lens, View};

/// Metres the air is lit, where lamps have a halo.
const REACH: f32 = 90.0;

const SIZE: [u32; 2] = [480, 270];
const FRAME: f32 = 1.0 / 60.0;
const SECONDS: f32 = 2.0;
/// Pictures of a sheet, and how many stand side by side.
const SHEET: usize = 12;
const COLUMNS: usize = 3;

/// An evening sea with lanterns, or a night of crystals.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Harbour,
    Cave,
}

struct Small {
    place: Place,
    props: Props,
    age: f32,
}

fn thing(size: Vec3, at: Vec3, turn: f32, colour: Vec3) -> Thing {
    let by = Affine3A::from_scale_rotation_translation(size, Quat::from_rotation_y(turn), at);
    Thing::new(by, colour)
}

/// Where lantern `i` hangs, and crystal `i` stands.
fn lantern(i: u32) -> Vec3 {
    let n = i as f32;
    vec3(
        -5.0 + n * 2.0,
        1.4 + 0.25 * (n * 1.7).sin(),
        -7.0 - (n % 2.0),
    )
}

fn crystal(i: u32) -> Vec3 {
    let turn = i as f32 / 14.0 * TAU;
    vec3(turn.cos() * 3.5, -1.0, -8.0 + turn.sin() * 3.0)
}

impl Small {
    fn new(place: Place) -> Self {
        let mut props = Props::default();
        match place {
            Place::Harbour => harbour(&mut props),
            Place::Cave => cave(&mut props),
        }
        Self {
            place,
            props,
            age: 0.0,
        }
    }
}

fn harbour(props: &mut Props) {
    let wood = vec3(0.25, 0.13, 0.06);
    let mut posts = vec![thing(
        vec3(14.0, 0.2, 3.0),
        vec3(0.0, -1.2, -7.5),
        0.0,
        wood,
    )];
    let mut glow = Vec::new();
    for i in 0..6 {
        let at = lantern(i);
        let post = vec3(at.x, -0.2, at.z);
        posts.push(thing(vec3(0.12, 2.8, 0.12), post, 0.0, wood));
        glow.push(thing(Vec3::splat(0.45), at, 0.0, vec3(1.0, 0.55, 0.2)).glow(1.6));
    }
    props.add(0, Layer::Solid, mesh::block(0.02), posts);
    props.add(0, Layer::Bare, mesh::ball(12), glow);
}

fn cave(props: &mut Props) {
    let rock = vec3(0.07, 0.08, 0.12);
    let ground = thing(vec3(30.0, 0.2, 30.0), vec3(0.0, -1.2, -8.0), 0.0, rock);
    props.add(0, Layer::Solid, mesh::block(0.02), vec![ground]);
    let shards = (0..14)
        .map(|i| {
            let n = i as f32;
            let high = 1.0 + 2.5 * hash(n);
            let colour = vec3(0.1, 0.5, 0.6).lerp(vec3(0.45, 0.15, 0.7), hash(n + 0.5));
            let at = crystal(i) + Vec3::Y * high * 0.5;
            thing(vec3(0.6, high, 0.6), at, n, colour)
                .glow(0.5)
                .rough(0.15)
        })
        .collect();
    props.add(0, Layer::Solid, mesh::tube(0.0, 6), shards);
    let heart = thing(Vec3::splat(1.2), vec3(0.0, 0.4, -8.0), 0.6, Vec3::ONE);
    props.add(
        0,
        Layer::Solid,
        mesh::ball(16),
        vec![heart.metal(1.0).rough(0.1)],
    );
}

impl Scene for Small {
    /// For the halos of the lanterns.
    fn air(&self) -> f32 {
        REACH
    }

    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        // own[0]: the horizon, own[1]: overhead, own[2].x: how many stars, own[2].y: water
        // below the horizon.
        fn sky(way: vec3f) -> vec3f {
            let up = saturate(way.y * 3. + .05);
            let cell = floor(way * 140.);
            let star = step(1. - frame.own[2].x, hash3(cell)) * up;
            let air = mix(frame.own[0].rgb, frame.own[1].rgb, sqrt(up)) + star * .8;
            if way.y >= 0. || frame.own[2].y == 0. { return air; }
            // The water mirrors the evening in broken streaks, darker towards the eye.
            let far = way.xz / -way.y;
            let ripple = noise(vec3f(far.x * 1.3, far.y * 5., frame.time * .7));
            let deep = saturate(-way.y * 4.);
            return mix(frame.own[0].rgb * (.2 + .8 * ripple * ripple), frame.own[1].rgb, deep);
        }
        fn glance(way: vec3f) -> vec3f {
            return mix(frame.own[0].rgb, frame.own[1].rgb, saturate(way.y));
        }
        fn spark(i: u32) -> Spark {
            let n = f32(i);
            let at = vec3f(hash1(n) * 10. - 5., hash1(n + .3) * 4. - 1., -4. - hash1(n + .7) * 8.);
            let drift = vec3f(sin(frame.time * .4 + n), sin(frame.time * .3 + n * 2.), 0.) * .2;
            return Spark(at + drift, .025, frame.own[3].rgb);
        }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, seconds: f32, _: &Sound) -> Setting {
        self.age += seconds;
        let mut own = [Vec4::ZERO; OWN];
        let breath = 1.0 + 0.15 * (self.age * 2.0).sin();
        let lamps = match self.place {
            Place::Harbour => {
                own[0] = vec3(0.55, 0.13, 0.05).extend(0.0);
                own[1] = vec3(0.008, 0.02, 0.1).extend(0.0);
                own[2] = Vec4::new(0.002, 1.0, 0.0, 0.0);
                own[3] = vec3(1.5, 0.7, 0.2).extend(0.0);
                (0..6)
                    .map(|i| Lamp::bulb(lantern(i), 6.0, kelvin(2200.0) * 3.0 * breath).halo(0.4))
                    .collect()
            }
            Place::Cave => {
                own[0] = vec3(0.01, 0.02, 0.05).extend(0.0);
                own[1] = vec3(0.0, 0.0, 0.01).extend(0.0);
                own[2].x = 0.006;
                own[3] = vec3(0.3, 1.2, 1.4).extend(0.0);
                let teal = vec3(0.1, 0.8, 0.9) * 7.0 * breath;
                let violet = vec3(0.6, 0.15, 1.0) * 7.0 / breath;
                vec![
                    Lamp::bulb(vec3(-2.5, 0.8, -6.5), 9.0, teal).halo(0.5),
                    Lamp::bulb(vec3(2.5, 1.2, -9.0), 9.0, violet).halo(0.5),
                ]
            }
        };
        let day = if self.place == Place::Harbour {
            0.6
        } else {
            0.15
        };
        Setting {
            sun: Sun {
                way: vec3(-0.6, 0.35, -0.7),
                colour: kelvin(3200.0) * 1.6 * day,
                beams: 0.3,
                about: vec3(0.0, 0.0, -8.0),
                radius: 10.0,
            },
            sky: Vec3::splat(0.12),
            ground: Vec3::splat(0.05),
            lamps,
            own,
            hidden: 0,
            dry: 0,
            sparks: 150,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.08,
            air: Air {
                haze: Haze {
                    colour: own[0].truncate() * 0.4,
                    density: 0.015,
                    height: 6.0,
                },
                ..Default::default()
            },
        }
    }
}

/// Where each scene is looked at from.
fn seat(place: Place) -> View {
    let (at, turn, height) = match place {
        Place::Harbour => (vec3(-1.5, 0.6, 0.0), -0.12, 0.85),
        Place::Cave => (vec3(1.5, 1.4, -0.5), 0.14, 1.0),
    };
    View {
        at,
        turned: Quat::from_rotation_y(turn) * Quat::from_rotation_x(-0.06),
        lens: Lens::even(height, SIZE[0] as f32 / SIZE[1] as f32),
    }
}

/// One frame of `new`, coming from `old` if given.
fn draw(
    gpu: &Gpu,
    stage: &mut Stage,
    view: View,
    time: f32,
    new: &mut dyn Scene,
    old: Option<&mut dyn Scene>,
) -> Vec<u8> {
    let sound = Ear::default().sound;
    let setting = new.step(FRAME, &sound);
    let now = Now {
        props: new.props(),
        setting: &setting,
        sound: &sound,
        time,
    };
    let pictures = match old {
        Some(old) => {
            let was = old.step(FRAME, &sound);
            let then = Now {
                props: old.props(),
                setting: &was,
                sound: &sound,
                time,
            };
            still_changing(gpu, stage, &[view], SIZE, &now, &then)
        }
        None => still(gpu, stage, &[view], SIZE, &now),
    };
    pictures.expect("a picture").remove(0)
}

/// The change from the harbour to the cave, the camera going along.
fn frames(gpu: &Gpu, quality: Quality, way: Way) -> Vec<Vec<u8>> {
    let (mut harbour, mut cave) = (Small::new(Place::Harbour), Small::new(Place::Cave));
    let mut stage = Stage::new(gpu, &harbour, quality).unwrap_or_else(|why| panic!("{why}"));
    let mut glide = Glide::at(seat(Place::Harbour));
    draw(gpu, &mut stage, glide.view(), 0.0, &mut harbour, None);

    let loaded = stage.loader(gpu).load(&cave).expect("a scene");
    let how = Change {
        way,
        seconds: SECONDS,
    };
    stage.change(gpu, loaded, how);
    glide.head_for(seat(Place::Cave), SECONDS);
    let all = (SECONDS / FRAME) as usize + 2;
    (1..=all)
        .map(|frame| {
            let time = frame as f32 * FRAME;
            let view = glide.step(FRAME);
            let old: Option<&mut dyn Scene> = stage.changing().then_some(&mut harbour);
            draw(gpu, &mut stage, view, time, &mut cave, old)
        })
        .collect()
}

/// `SHEET` of the frames, evenly taken, on one picture.
fn sheet(path: &Path, frames: &[Vec<u8>]) {
    let [wide, high] = SIZE.map(|n| n as usize);
    let rows = SHEET.div_ceil(COLUMNS);
    let mut all = vec![0; wide * COLUMNS * high * rows * 4];
    for i in 0..SHEET {
        let picture = &frames[i * (frames.len() - 1) / (SHEET - 1)];
        let (column, row) = (i % COLUMNS, i / COLUMNS);
        for (y, line) in picture.chunks_exact(wide * 4).enumerate() {
            let at = ((row * high + y) * wide * COLUMNS + column * wide) * 4;
            all[at..at + line.len()].copy_from_slice(line);
        }
    }
    let file = std::fs::File::create(path).expect("a file");
    let size = [wide * COLUMNS, high * rows].map(|n| n as u32);
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(&all).expect("a picture");
}

fn ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1e3
}

/// How the ride is made ready while the harbour is drawn.
#[derive(Clone, Copy)]
enum By {
    /// Between two frames, on the thread that draws.
    Drawing,
    Another,
}

fn load(loader: &Loader) -> klang_buehne::stage::Loaded {
    loader.load(&Ride::default()).expect("the ride")
}

/// The longest frame while the ride, the heaviest scene there is, is loaded, and the first
/// frames after changing to it.
fn loading(gpu: &Gpu, quality: Quality, by: By) {
    let mut harbour = Small::new(Place::Harbour);
    let mut stage = Stage::new(gpu, &harbour, quality).unwrap_or_else(|why| panic!("{why}"));
    let view = seat(Place::Harbour);
    let mut time = 0.0;
    let mut frame = |stage: &mut Stage, harbour: &mut Small| {
        time += FRAME;
        let start = Instant::now();
        draw(gpu, stage, view, time, harbour, None);
        ms(start)
    };
    let usual: f32 = (0..30)
        .map(|_| frame(&mut stage, &mut harbour))
        .sum::<f32>()
        / 30.0;

    let loader = stage.loader(gpu);
    let start = Instant::now();
    let (mut longest, loaded) = match by {
        By::Drawing => {
            let loaded = load(&loader);
            let alone = ms(start);
            (alone + frame(&mut stage, &mut harbour), loaded)
        }
        By::Another => {
            let job = std::thread::spawn(move || load(&loader));
            let mut longest = 0.0f32;
            while !job.is_finished() {
                longest = longest.max(frame(&mut stage, &mut harbour));
            }
            (longest, job.join().expect("a thread"))
        }
    };
    let ready = ms(start);
    longest = longest.max(frame(&mut stage, &mut harbour));
    let how = match by {
        By::Drawing => "on the drawing thread",
        By::Another => "on another thread",
    };
    println!(
        "load {how}: usual frame {usual:.1} ms, longest {longest:.1} ms, ready after {ready:.0} ms"
    );

    let start = Instant::now();
    stage.change(gpu, loaded, Change::CALM);
    let change = ms(start);

    // The first frames of a new scene: what a driver still builds at its first draw.
    let mut ride = Ride::default();
    let mut next = || {
        time += FRAME;
        let start = Instant::now();
        let old: Option<&mut dyn Scene> = Some(&mut harbour);
        draw(gpu, &mut stage, view, time, &mut ride, old);
        ms(start)
    };
    let first = next();
    let then: f32 = (0..10).map(|_| next()).sum::<f32>() / 10.0;
    println!("  change() {change:.1} ms, first frame both {first:.1} ms, then {then:.1} ms");
}

/// Mean milliseconds of a frame before, during and after a change.
fn costs(gpu: &Gpu, name: &str, quality: Quality) {
    let (mut harbour, mut cave) = (Small::new(Place::Harbour), Small::new(Place::Cave));
    let mut stage = Stage::new(gpu, &harbour, quality).unwrap_or_else(|why| panic!("{why}"));
    let view = seat(Place::Harbour);
    let mut count = 0;
    let mut mean = |stage: &mut Stage, new: &mut Small, mut old: Option<&mut Small>| {
        let start = Instant::now();
        for _ in 0..30 {
            count += 1;
            let old = old.as_deref_mut().map(|o| o as &mut dyn Scene);
            draw(gpu, stage, view, count as f32 * FRAME, new, old);
        }
        ms(start) / 30.0
    };
    mean(&mut stage, &mut harbour, None);
    let before = mean(&mut stage, &mut harbour, None);
    let loaded = stage.loader(gpu).load(&cave).expect("a scene");
    stage.change(gpu, loaded, Change::CALM);
    let during = mean(&mut stage, &mut cave, Some(&mut harbour));
    mean(&mut stage, &mut cave, Some(&mut harbour));
    mean(&mut stage, &mut cave, Some(&mut harbour));
    let after = mean(&mut stage, &mut cave, None);
    println!("{name}: harbour {before:.1} ms, changing {during:.1} ms, cave {after:.1} ms");
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let folder = Path::new(&folder);
    std::fs::create_dir_all(folder).expect("the folder");
    let gpu = Gpu::own().expect("a Vulkan driver");
    println!("{} ({})", gpu.name, gpu.driver);
    let ways = [
        ("fade-high", Quality::HIGH, Way::Fade),
        ("fade-low", Quality::LOW, Way::Fade),
        ("black", Quality::HIGH, Way::Through(Vec3::ZERO)),
        ("light", Quality::HIGH, Way::Through(vec3(1.1, 0.9, 0.65))),
    ];
    for (name, quality, way) in ways {
        let path = folder.join(format!("{name}.png"));
        sheet(&path, &frames(&gpu, quality, way));
    }
    for by in [By::Drawing, By::Another] {
        loading(&gpu, Quality::MIDDLE, by);
    }
    for (name, quality) in [
        ("high", Quality::HIGH),
        ("middle", Quality::MIDDLE),
        ("low", Quality::LOW),
        ("plain", Quality::PLAIN),
    ] {
        costs(&gpu, name, quality);
    }
}
