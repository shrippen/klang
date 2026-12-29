//! Draws the night globe without a window, from the data the sketch's scripts prepare.
//!
//!   cargo run --release -p klang-buehne --example globe -- still <data> <folder> [w h]
//!   cargo run --release -p klang-buehne --example globe -- video <data> [w h] | ffmpeg …
//!   cargo run --release -p klang-buehne --example globe -- cost <data> [w h]

use std::io::Write;
use std::path::Path;

use klang_buehne::glam::Vec3;
use klang_buehne::globe::{self, Eye, Globe, Kind, Map, Place};
use klang_buehne::gpu::Gpu;
use klang_buehne::picture::Picture;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const FRAME: f32 = 1.0 / 30.0;
const FACE: u32 = 1024;
/// 29 December 2026, 00:00 UTC.
const DAY: f64 = 1_798_502_400.0;
/// Frames before a still: pictures arrive, names fade in.
const SETTLE: u32 = 24;

struct Name {
    size: [u32; 2],
    cover: Vec<u8>,
}

struct Data {
    names: Vec<Name>,
    words: Vec<String>,
    faces: Vec<Vec<u8>>,
}

fn read(folder: &Path, name: &str) -> Vec<u8> {
    std::fs::read(folder.join(name)).unwrap_or_else(|why| panic!("{name}: {why}"))
}

fn lines(bytes: &[u8]) -> Vec<Vec<Vec3>> {
    let mut at = 0;
    let mut out = Vec::new();
    while at < bytes.len() {
        let count = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("a count")) as usize;
        at += 4;
        let line = bytes[at..at + count * 12]
            .as_chunks::<12>()
            .0
            .iter()
            .map(|p| {
                let v = |i: usize| f32::from_le_bytes(p[i..i + 4].try_into().expect("a number"));
                Vec3::new(v(0), v(4), v(8))
            })
            .collect();
        at += count * 12;
        out.push(line);
    }
    out
}

fn names(bytes: &[u8]) -> Vec<Name> {
    let mut at = 0;
    let mut out = Vec::new();
    while at < bytes.len() {
        let side = |i: usize| u32::from(u16::from_le_bytes([bytes[i], bytes[i + 1]]));
        let size = [side(at), side(at + 2)];
        let long = (size[0] * size[1]) as usize;
        out.push(Name {
            size,
            cover: bytes[at + 4..at + 4 + long].to_vec(),
        });
        at += 4 + long;
    }
    out
}

fn load(folder: &Path) -> (Map, Data) {
    let names = names(&read(folder, "namen.bin"));
    let table = String::from_utf8(read(folder, "orte.tsv")).expect("text");
    let mut words = Vec::new();
    let places = table
        .lines()
        .zip(&names)
        .map(|(row, name)| {
            let cells: Vec<&str> = row.split('\t').collect();
            words.push(cells[5].to_string());
            Place {
                lat: cells[0].parse().expect("a latitude"),
                lon: cells[1].parse().expect("a longitude"),
                stations: cells[2].parse().expect("a count"),
                kind: if cells[3] == "0" {
                    Kind::Town
                } else {
                    Kind::Region
                },
                name_shape: name.size[0] as f32 / name.size[1] as f32,
            }
        })
        .collect();
    let map = Map {
        places,
        coasts: lines(&read(folder, "kuesten.bin")),
        borders: lines(&read(folder, "grenzen.bin")),
    };
    let faces = (0..globe::FACES)
        .map(|i| read(folder, &format!("face{i}.rgba")))
        .collect();
    (
        map,
        Data {
            names,
            words,
            faces,
        },
    )
}

struct Trip {
    globe: Globe,
    stage: Stage,
    ear: Ear,
    data: Data,
    size: [u32; 2],
    time: f32,
}

/// A song of 110 beats a minute: the bass on the beat.
fn heard(time: f32) -> Heard {
    let beats = time * 110.0 / 60.0;
    let low = (1.0 - beats.fract()).powi(2);
    Heard {
        level: 0.55 + 0.2 * (time * 2.3).sin(),
        low,
        mid: 0.5,
        high: 0.3,
        beats: beats as i32,
        bands: [0.4; BANDS],
        running: true,
    }
}

impl Trip {
    fn new(gpu: &Gpu, folder: &Path, size: [u32; 2]) -> Self {
        let (map, data) = load(folder);
        let mut globe = Globe::new(map);
        globe.frame(size[0] as f32 / size[1] as f32, size[1], 0.0);
        let mut stage =
            Stage::new(gpu, &globe, Quality::HIGH).unwrap_or_else(|why| panic!("{why}"));
        for (id, face) in (0..).zip(&data.faces) {
            let picture = Picture::colour(FACE, FACE, face).expect("a face");
            stage.picture(id, picture).expect("room");
        }
        Self {
            globe,
            stage,
            ear: Ear::default(),
            data,
            size,
            time: 0.0,
        }
    }

    fn step(&mut self) -> Setting {
        self.time += FRAME;
        self.ear.hear(&heard(self.time), FRAME);
        let setting = self.globe.step(FRAME, &self.ear.sound);
        for named in self.globe.named() {
            let name = &self.data.names[named.place];
            let ink = Picture::ink(name.size[0], name.size[1], &name.cover).expect("a name");
            self.stage.picture(named.id, ink).expect("room");
        }
        setting
    }

    fn draw(&mut self, gpu: &Gpu, setting: &Setting) -> Vec<u8> {
        let now = Now {
            props: self.globe.props(),
            setting,
            sound: &self.ear.sound,
            time: self.time,
        };
        let view = self.globe.view();
        let mut pixels = still(gpu, &mut self.stage, &[view], self.size, &now).expect("a picture");
        pixels.remove(0)
    }

    /// The place with most stations of that name.
    fn find(&self, name: &str) -> Option<usize> {
        self.data.words.iter().position(|w| w == name)
    }
}

fn save(path: &Path, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

/// Name, hour UTC, latitude, longitude, height, chosen place's name.
type Look = (&'static str, f64, f32, f32, f32, &'static str);

const LOOKS: [Look; 7] = [
    ("1_kugel", 19.5, 24.0, 2.0, 3.0, ""),
    ("2_europa", 21.0, 48.5, 10.0, 0.62, ""),
    ("3_ort", 21.0, 52.52, 13.405, 0.16, "Berlin"),
    ("4_land", 21.0, 50.96, 9.68, 0.3, "in Deutschland"),
    ("5_daemmerung", 5.0, 30.0, 16.0, 1.5, ""),
    ("6_datumsgrenze", 9.0, 52.0, 179.0, 1.6, ""),
    ("7_pol", 12.0, 86.0, 20.0, 1.4, ""),
];

fn stills(gpu: &Gpu, trip: &mut Trip, folder: &Path) {
    for (name, hour, lat, lon, height, chosen) in LOOKS {
        trip.globe.clock(DAY + hour * 3600.0);
        trip.globe.look(Eye { lat, lon, height });
        let chosen = trip.find(chosen);
        trip.globe.choose(chosen);
        let mut setting = trip.step();
        for _ in 0..SETTLE {
            trip.draw(gpu, &setting);
            setting = trip.step();
        }
        let pixels = trip.draw(gpu, &setting);
        save(&folder.join(format!("{name}.png")), trip.size, &pixels);
    }
}

fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Turn, come to rest, go down to Berlin, listen.
fn way_of(t: f32) -> Eye {
    let turn = eased(t / 6.5);
    let down = eased((t - 6.5) / 5.5);
    let settle = eased((t - 5.5) / 4.0);
    let height = (3.0_f32.ln() + (0.17_f32.ln() - 3.0_f32.ln()) * down).exp();
    Eye {
        lat: 18.0 + 27.0 * turn + 7.52 * settle,
        lon: -105.0 + 112.0 * turn + 6.405 * settle,
        height,
    }
}

fn video(gpu: &Gpu, trip: &mut Trip) {
    const SECONDS: f32 = 15.0;
    let berlin = trip.find("Berlin");
    trip.globe.clock(DAY + 20.0 * 3600.0);
    let mut out = std::io::stdout().lock();
    for frame in 0..(SECONDS / FRAME).round() as u32 {
        let t = frame as f32 * FRAME;
        trip.globe.look(way_of(t));
        trip.globe.choose(berlin.filter(|_| t > 11.6));
        let setting = trip.step();
        let pixels = trip.draw(gpu, &setting);
        out.write_all(&pixels).expect("a pipe");
    }
}

fn cost(gpu: &Gpu, trip: &mut Trip) {
    trip.stage.meter(gpu);
    let mut out = std::io::stdout().lock();
    for (name, hour, lat, lon, height, chosen) in LOOKS {
        trip.globe.clock(DAY + hour * 3600.0);
        trip.globe.look(Eye { lat, lon, height });
        let chosen = trip.find(chosen);
        trip.globe.choose(chosen);
        let mut times = Vec::new();
        let mut passes = Vec::new();
        for frame in 0..90 {
            let setting = trip.step();
            trip.draw(gpu, &setting);
            let spent = trip.stage.spent(gpu);
            if frame >= 30 {
                times.push(spent.card_ms.unwrap_or(0.0));
                passes = spent.passes;
            }
        }
        times.sort_by(f32::total_cmp);
        let (middle, late) = (times[times.len() / 2], times[times.len() * 95 / 100]);
        let parts: Vec<String> = passes
            .iter()
            .map(|(n, ms)| format!("{n} {ms:.2}"))
            .collect();
        writeln!(
            out,
            "{name}: median {middle:.2} ms, 95 % {late:.2} ms; {}",
            parts.join(", ")
        )
        .expect("a pipe");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().expect("still, video or cost").as_str();
    let data = Path::new(args.get(1).expect("the data's folder"));
    let rest = if what == "still" { 3 } else { 2 };
    let number = |i: usize, or: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let size = [number(rest, 1920), number(rest + 1, 1080)];

    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    let mut trip = Trip::new(&gpu, data, size);
    match what {
        "still" => stills(&gpu, &mut trip, Path::new(&args[2])),
        "video" => video(&gpu, &mut trip),
        _ => cost(&gpu, &mut trip),
    }
}
