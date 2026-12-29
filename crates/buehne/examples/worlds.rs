//! Pictures, videos and card times of the worlds in draft. `KLANG_WORLD`: riff (the default),
//! tinte, kristall. `KLANG_COAST`: the morning (gold, pastel,
//! klar), two with a `:` for the coast left and the one come to.
//!
//!   worlds still <way> <leise|laut> <width> <height> <out> <second>...   PNG files <out>-<second>.png
//!   worlds video <way> <seconds> <width> <height>                        raw RGBA frames to stdout
//!   worlds time <way> <second> <frames>                                  card time at 4K HIGH
//!
//! <way>: fahrt, bahnsteig, or `from:to` of stadt, bergwerk, loch, kueste, riff.
//! `KLANG_SIGN`, `KLANG_COVER`: raw RGBA pictures.

#![allow(clippy::print_stdout)]

use std::io::Write;

use klang_buehne::gpu::Gpu;
use klang_buehne::picture::Picture;
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::{Line, Stop};
use klang_buehne::ride::world::{Dawn, Kind};
use klang_buehne::ride::{self, Ride};
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{FORMAT, Now, Shot, Stage};
use klang_buehne::still::still;
use klang_buehne::wgpu;

const FRAME: f32 = 1.0 / 60.0;
/// When the next song is chosen: for the platform and the way from the city.
const SWITCH: f32 = 20.0;
/// Seconds of the quiet verse before a picture of it.
const QUIET_FOR: f32 = 6.0;

#[derive(Clone, Copy)]
enum Loudness {
    Quiet,
    Loud,
}

/// A calm song: a soft bass at 84 a minute; loud is its chorus.
fn heard(time: f32, loudness: Loudness) -> Heard {
    let beat = (time * 1.4).fract();
    let much = match loudness {
        Loudness::Quiet => 0.16,
        Loudness::Loud => 1.0,
    };
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        let n = i as f32;
        *band = much * (0.55 + 0.4 * (time * (1.0 + n * 0.21) + n).sin()) * (1.0 - n * 0.012);
    }
    Heard {
        level: much * 0.8,
        low: much * (1.0 - beat * 0.6).powi(2),
        mid: much * (0.65 + 0.3 * (time * 1.7).sin()),
        high: much * (0.6 + 0.4 * (time * 3.1).sin().abs()),
        beats: (time * 1.4) as i32,
        bands,
        running: true,
    }
}

struct Way {
    ride: Ride,
    ear: Ear,
    time: f32,
    loudness: Loudness,
    switches: bool,
}

fn kind(name: &str) -> Kind {
    match name {
        "stadt" => Kind::City,
        "bergwerk" => Kind::Mine,
        "loch" => Kind::Hole,
        "kueste" => Kind::Coast,
        "tinte" => Kind::Ink,
        "kristall" => Kind::Crystal,
        _ => Kind::Reef,
    }
}

/// The mornings asked for: of the coast left and of the one come to.
fn dawns() -> [Dawn; 2] {
    let asked = std::env::var("KLANG_COAST").unwrap_or_default();
    let mut both = asked.split(':').map(|name| match name {
        "pastel" => Dawn::Pastel,
        "klar" => Dawn::Clear,
        _ => Dawn::Gold,
    });
    let first = both.next().unwrap_or_default();
    [first, both.next().unwrap_or(first)]
}

fn raw(variable: &str, width: u32, height: u32) -> Picture {
    let file = std::env::var(variable).expect(variable);
    let pixels = std::fs::read(file).expect("a raw picture");
    Picture::colour(width, height, &pixels).expect("a picture that fits")
}

impl Way {
    fn new(stage: &mut Stage, way: &str, loudness: Loudness) -> Self {
        let own = std::env::var("KLANG_WORLD").unwrap_or_else(|_| "riff".into());
        let (first, next) = way.split_once(':').unwrap_or((&own, &own));
        let [left, come] = dawns();
        let mut ride = Ride::default();
        ride.line = Line {
            stops: (0..3)
                .map(|key| Stop {
                    key,
                    kind: kind(if key == 0 { first } else { next }),
                    dawn: if key == 0 { left } else { come },
                })
                .collect(),
            current: Some(0),
            left: Some(200.0),
            running: true,
            again: false,
            bpm: Some(84.0),
        };
        stage
            .picture(ride::COVER, raw("KLANG_COVER", 512, 512))
            .expect("room");
        let mut way = Self {
            ride,
            ear: Ear::default(),
            time: 0.0,
            loudness,
            switches: way != "fahrt",
        };
        way.mooded();
        way
    }

    /// `KLANG_DARK`: a sad song.
    fn mooded(&mut self) {
        let mut mood = klang_buehne::sound::Mood::default();
        if std::env::var_os("KLANG_DARK").is_some() {
            mood.valence = 0.15;
        }
        self.ear.set_mood(mood);
    }

    fn frame(&mut self, stage: &mut Stage) -> Setting {
        if self.switches && self.time >= SWITCH && self.ride.line.current == Some(0) {
            (self.ride.line.current, self.ride.line.left) = (Some(1), Some(200.0));
        }
        self.time += FRAME;
        self.ear.hear(&heard(self.time, self.loudness), FRAME);
        let setting = self.ride.step(FRAME, &self.ear.sound);
        if let Some((slot, _)) = self.ride.sign_wanted() {
            stage
                .picture(slot, raw("KLANG_SIGN", 880, 172))
                .expect("room");
        }
        setting
    }

    fn to(&mut self, stage: &mut Stage, until: f32) -> Setting {
        let mut setting = self.frame(stage);
        while self.time < until {
            setting = self.frame(stage);
        }
        setting
    }

    fn picture(&self, gpu: &Gpu, stage: &mut Stage, size: [u32; 2], setting: &Setting) -> Vec<u8> {
        let view = self.ride.view(size[0] as f32 / size[1] as f32);
        let now = Now {
            props: self.ride.props(),
            setting,
            sound: &self.ear.sound,
            time: self.ride.time(),
        };
        let mut pixels = still(gpu, stage, &[view], size, &now).expect("a picture");
        pixels.swap_remove(0)
    }
}

fn save(path: &str, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

/// Card time of `frames` frames from `from` on: median, 95th percentile and worst.
fn time(gpu: &Gpu, stage: &mut Stage, way: &mut Way, from: f32, frames: u32) {
    let size = [3840, 2160];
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
    let target = texture.create_view(&Default::default());
    stage.meter(gpu);
    way.to(stage, from);
    let mut all = Vec::new();
    let mut passes = std::collections::BTreeMap::<String, f32>::new();
    for frame in 0..frames + 30 {
        let setting = way.frame(stage);
        let shot = Shot {
            view: way.ride.view(16.0 / 9.0),
            target: &target,
            size,
        };
        let now = Now {
            props: way.ride.props(),
            setting: &setting,
            sound: &way.ear.sound,
            time: way.ride.time(),
        };
        let mut orders = gpu.device.create_command_encoder(&Default::default());
        stage.draw(gpu, &mut orders, &[shot], &now);
        gpu.queue.submit([orders.finish()]);
        let spent = stage.spent(gpu);
        if frame >= 30 {
            all.push(spent.card_ms.expect("a card with a clock"));
            for (name, ms) in &spent.passes {
                *passes.entry(name.to_string()).or_default() += ms / frames as f32;
            }
        }
    }
    all.sort_by(f32::total_cmp);
    println!(
        "card median {:.2} ms, p95 {:.2} ms, worst {:.2} ms; mean passes {passes:.2?}",
        all[all.len() / 2],
        all[all.len() * 95 / 100],
        all[all.len() - 1]
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<f32>().expect("a number");
    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut stage =
        Stage::new(&gpu, &Ride::default(), Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
    match args[0].as_str() {
        "still" => {
            let loudness = if args[2] == "laut" {
                Loudness::Loud
            } else {
                Loudness::Quiet
            };
            // The ear measures a song by its own loudest: a quiet verse comes after it.
            let mut way = Way::new(&mut stage, &args[1], Loudness::Loud);
            let size = [number(3) as u32, number(4) as u32];
            for second in 6..args.len() {
                way.to(&mut stage, number(second) - QUIET_FOR);
                way.loudness = loudness;
                let setting = way.to(&mut stage, number(second));
                way.loudness = Loudness::Loud;
                let pixels = way.picture(&gpu, &mut stage, size, &setting);
                save(&format!("{}-{}.png", args[5], args[second]), size, &pixels);
            }
        }
        "video" => {
            // A chorus before the start, then a quiet verse, then the chorus again.
            let mut way = Way::new(&mut stage, &args[1], Loudness::Loud);
            let size = [number(3) as u32, number(4) as u32];
            way.to(&mut stage, 6.0);
            way.loudness = Loudness::Quiet;
            let frames = (number(2) * 30.0) as u32;
            let mut out = std::io::stdout().lock();
            for frame in 0..frames {
                if frame == frames * 2 / 5 {
                    way.loudness = Loudness::Loud;
                }
                way.frame(&mut stage);
                let setting = way.frame(&mut stage);
                let pixels = way.picture(&gpu, &mut stage, size, &setting);
                out.write_all(&pixels).expect("a pipe");
            }
        }
        "time" => {
            let mut way = Way::new(&mut stage, &args[1], Loudness::Loud);
            time(&gpu, &mut stage, &mut way, number(2), number(3) as u32);
        }
        other => panic!("unknown: {other}"),
    }
}
