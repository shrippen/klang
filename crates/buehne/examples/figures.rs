//! Figures from a model (`tests/models/figure.glb`): eight moments of a stride, and fifty
//! dancing to a beat, into PNG files.
//!
//!   cargo run --release -p klang-buehne --example figures -- <folder>
//!
//! What 1, 50 and 1000 moving figures cost a frame, on the processor and on the card:
//!
//!   cargo run --release -p klang-buehne --example figures -- cost [width height]
// An example that reports numbers prints them.
#![allow(clippy::print_stdout)]

use std::borrow::Cow;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use klang_buehne::air::{Air, Haze};
use klang_buehne::glam::{Affine3A, Quat, Vec3, Vec4, vec3};
use klang_buehne::gpu::Gpu;
use klang_buehne::light::{Lamp, Sun, kelvin};
use klang_buehne::mesh::{self, hash};
use klang_buehne::model::{Model, Pose};
use klang_buehne::props::{Id, Layer, Props, Thing};
use klang_buehne::quality::Quality;
use klang_buehne::scene::{OWN, Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard, Sound};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::view::{Lens, View};
use klang_buehne::wgpu;

const FIGURE: &[u8] = include_bytes!("../tests/models/figure.glb");
const SIZE: [u32; 2] = [1600, 900];
const FRAME: f32 = 1.0 / 60.0;
/// Beats a second.
const BEATS: f32 = 2.0;
/// Beats a dance of `figure.glb` lasts.
const BEATS_A_DANCE: f32 = 4.0;
const COUNTS: [usize; 3] = [1, 50, 1000];
const TIMED: usize = 60;

/// What the hall shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Show {
    Stride,
    Dance(usize),
}

struct Hall {
    props: Props,
    figure: Arc<Model>,
    ids: Vec<(Id, Pose)>,
    show: Show,
    beats: f32,
}

fn placed(at: Vec3, turn: f32, size: Vec3, tint: Vec3) -> Thing {
    let turn = Quat::from_rotation_y(turn);
    Thing::new(
        Affine3A::from_scale_rotation_translation(size, turn, at),
        tint,
    )
}

/// Where figure `n` of a show stands, how it is turned and tinted, and what it does first.
fn stood(figure: &Model, show: Show, n: usize) -> (Thing, Pose) {
    let clip = |name| figure.clip(name).expect("a clip");
    match show {
        Show::Stride => {
            let at = vec3(n as f32 * 1.05 - 3.67, 0.0, 0.0);
            let phase = n as f32 / 8.0 * figure.length(clip("walk"));
            let thing = placed(at, FRAC_PI_2 * 0.82, Vec3::ONE, Vec3::ONE);
            (thing, Pose::at(clip("walk"), phase))
        }
        Show::Dance(all) => {
            let wide = if all > 100 { 40 } else { 10 };
            let (column, row) = (n % wide, n / wide);
            let apart = if all > 100 { 0.8 } else { 1.05 };
            let shift = (row % 2) as f32 * 0.5 - (wide as f32 - 1.0) * 0.5;
            let at = vec3((column as f32 + shift) * apart, 0.0, -(row as f32) * 1.1);
            let shade = |k: f32| 0.45 + 1.1 * hash(n as f32 + k);
            let tint = vec3(shade(0.1), shade(0.4), shade(0.7));
            let height = Vec3::splat(0.9 + 0.2 * hash(n as f32 * 3.1));
            let turn = (hash(n as f32 * 1.7) - 0.5) * 0.5;
            // Rows a beat apart: a wave through the room.
            let start = row as f32 / BEATS_A_DANCE * figure.length(clip("dance"));
            (
                placed(at, turn, height, tint),
                Pose::at(clip("dance"), start),
            )
        }
    }
}

impl Hall {
    fn new(show: Show) -> Self {
        let figure = Arc::new(Model::from_glb(FIGURE).unwrap_or_else(|why| panic!("{why}")));
        let mut props = Props::default();
        let ground = placed(
            vec3(0.0, -0.1, -8.0),
            0.0,
            vec3(80.0, 0.2, 60.0),
            vec3(0.17, 0.14, 0.13),
        );
        // Bare: a floor that casts no shadow cannot shade itself.
        props.add(0, Layer::Bare, mesh::block(0.001), vec![ground.rough(0.5)]);
        let group = props.add_model(0, Layer::Solid, figure.clone(), Vec::new());
        let count = match show {
            Show::Stride => 8,
            Show::Dance(all) => all,
        };
        let ids = (0..count)
            .map(|n| {
                let (thing, pose) = stood(&figure, show, n);
                let id = props.insert(group, thing);
                props.pose(id, pose);
                (id, pose)
            })
            .collect();
        Self {
            props,
            figure,
            ids,
            show,
            beats: 0.0,
        }
    }

    fn view(&self, aspect: f32) -> View {
        let (at, down, high) = match self.show {
            Show::Stride => (vec3(0.0, 2.3, 7.6), -0.2, 0.64),
            Show::Dance(all) if all > 100 => (vec3(0.0, 9.0, 11.0), -0.42, 0.8),
            Show::Dance(_) => (vec3(0.0, 4.0, 7.4), -0.36, 0.76),
        };
        View {
            at,
            turned: Quat::from_rotation_x(down),
            lens: Lens::even(high, aspect),
        }
    }
}

impl Scene for Hall {
    fn shader(&self) -> Cow<'static, str> {
        "
        fn bend(at: vec3f, c: Corner) -> vec3f { return at; }
        fn surface(p: Point) -> Stuff {
            return Stuff(p.tint.rgb * p.paint, p.tint.w, p.stuff.x, p.tint.rgb * p.stuff.y, p.normal);
        }
        fn sheet(p: Point) -> vec4f { return vec4f(0.); }
        fn sky(way: vec3f) -> vec3f {
            return mix(vec3f(.05, .03, .045), vec3f(.008, .012, .035), saturate(way.y * 3. + .3));
        }
        fn glance(way: vec3f) -> vec3f { return sky(way); }
        fn spark(i: u32) -> Spark { return Spark(vec3f(0.), 0., vec3f(0.)); }
        "
        .into()
    }

    fn props(&self) -> &Props {
        &self.props
    }

    fn step(&mut self, _: f32, sound: &Sound) -> Setting {
        let beats = (sound.count - self.beats).clamp(0.0, 1.0);
        self.beats = sound.count;
        if let Show::Dance(_) = self.show {
            let dance = self.figure.clip("dance").expect("a dance");
            let tempo = self.figure.length(dance) / BEATS_A_DANCE;
            for (id, pose) in &mut self.ids {
                pose.step(&self.figure, beats, tempo);
                self.props.pose(*id, *pose);
            }
        }

        let stride = self.show == Show::Stride;
        let pulse = 0.6 + 0.8 * sound.low;
        let spot = |x: f32, colour: Vec3| {
            let at = vec3(x, 4.5, 0.5);
            Lamp::spot(at, 14.0, colour, vec3(-x * 0.6, -4.5, -3.0), 0.65)
        };
        let lamps = if stride {
            vec![spot(-2.5, kelvin(3200.0) * 9.0)]
        } else {
            let turn = (sound.count * TAU / 8.0).sin() * 1.5;
            vec![
                spot(-4.0 + turn, vec3(1.0, 0.22, 0.45) * 32.0 * pulse),
                spot(4.0 - turn, vec3(0.15, 0.55, 1.0) * 32.0 * pulse),
                spot(turn, kelvin(3000.0) * 16.0),
            ]
        };
        let day = if stride { 1.0 } else { 0.25 };
        Setting {
            sun: Sun {
                way: vec3(-0.45, 0.62, 0.64).normalize(),
                colour: vec3(2.6, 2.2, 1.8) * day,
                beams: 0.0,
                about: vec3(0.0, 0.0, -2.0),
                radius: 14.0,
            },
            sky: vec3(0.17, 0.2, 0.32),
            ground: vec3(0.11, 0.08, 0.06),
            lamps,
            own: [Vec4::ZERO; OWN],
            hidden: 0,
            dry: 0,
            sparks: 0,
            close: Vec::new(),
            exposure: 1.0,
            bloom: 0.05,
            air: Air {
                haze: Haze {
                    colour: vec3(0.012, 0.01, 0.022),
                    density: 0.02,
                    height: 3.0,
                },
                ..Default::default()
            },
        }
    }
}

fn heard(time: f32) -> Heard {
    let low = (1.0 - (time * BEATS).fract()).powi(2);
    Heard {
        level: 0.4 + 0.4 * low,
        low,
        mid: 0.5,
        high: 0.3,
        beats: (time * BEATS) as i32,
        bands: [0.4; BANDS],
        running: true,
    }
}

fn save(path: &Path, pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, SIZE[0], SIZE[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn pictures(gpu: &Gpu, folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder");
    let shows = [("gang", Show::Stride), ("tanz", Show::Dance(50))];
    for (name, show) in shows {
        let mut hall = Hall::new(show);
        let mut stage = Stage::new(gpu, &hall, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        let mut ear = Ear::default();
        let mut setting = hall.step(0.0, &ear.sound);
        for frame in 1..=125 {
            ear.hear(&heard(frame as f32 * FRAME), FRAME);
            setting = hall.step(FRAME, &ear.sound);
        }
        let now = Now {
            props: hall.props(),
            setting: &setting,
            sound: &ear.sound,
            time: 2.0,
        };
        let view = hall.view(SIZE[0] as f32 / SIZE[1] as f32);
        let picture = still(gpu, &mut stage, &[view], SIZE, &now).expect("a picture");
        save(&folder.join(format!("{name}.png")), &picture[0]);
    }
}

fn median(mut all: Vec<f32>) -> f32 {
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(0.0)
}

fn canvas(gpu: &Gpu, size: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

/// Median milliseconds of a frame of `count` dancers: posing them in the scene, the
/// engine's work on the processor (bones and orders), and until the card is done.
fn timed(gpu: &Gpu, count: usize, size: [u32; 2]) -> [f32; 3] {
    let mut hall = Hall::new(Show::Dance(count));
    let mut stage = Stage::new(gpu, &hall, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    let target = canvas(gpu, size);
    let view = hall.view(size[0] as f32 / size[1] as f32);
    let ms = |from: Instant| from.elapsed().as_secs_f32() * 1e3;
    let mut all: [Vec<f32>; 3] = Default::default();
    for frame in 1..=TIMED {
        ear.hear(&heard(frame as f32 * FRAME), FRAME);
        let start = Instant::now();
        let setting = hall.step(FRAME, &ear.sound);
        all[0].push(ms(start));

        let start = Instant::now();
        let now = Now {
            props: hall.props(),
            setting: &setting,
            sound: &ear.sound,
            time: frame as f32 * FRAME,
        };
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        let shot = Shot {
            view,
            target: &target,
            size,
        };
        stage.draw(gpu, &mut orders, &[shot], &now);
        let orders = orders.finish();
        all[1].push(ms(start));

        let start = Instant::now();
        gpu.queue.submit([orders]);
        stage.sent(gpu);
        gpu.finish();
        all[2].push(ms(start));
    }
    all.map(median)
}

fn cost(gpu: &Gpu, size: [u32; 2]) {
    println!("{} at {}x{}, HIGH, ms a frame", gpu.name, size[0], size[1]);
    println!("figures   scene   engine (CPU)   card");
    for count in COUNTS {
        let [scene, engine, card] = timed(gpu, count, size);
        println!("{count:>7} {scene:>7.3} {engine:>14.3} {card:>6.1}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let gpu = Gpu::own().expect("a Vulkan driver");
    match args.first().map(String::as_str) {
        Some("cost") => {
            let number = |i: usize, or| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
            cost(&gpu, [number(1, SIZE[0]), number(2, SIZE[1])]);
        }
        Some(folder) => pictures(&gpu, Path::new(folder)),
        None => println!("figures <folder> | figures cost [width height]"),
    }
}
