//! Draws the night globe without a window, with places and written names from a folder:
//!
//!   cargo run --release -p klang-buehne --example globe -- still <data> <folder> [w h]
//!   cargo run --release -p klang-buehne --example globe -- cost <data> [w h]
//!
//! `<data>` holds `orte.tsv` (a place a line: latitude, longitude, stations, 0 for a town or
//! 1 for an area, country code, name) and `namen.bin` (for each in the same order: width and
//! height as u16, then a byte of coverage a pixel).
// A program that prints.
#![allow(clippy::print_stdout)]

mod shared;

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use klang_buehne::globe::{Chosen, Eye, Globe, Kind, Place};
use klang_buehne::gpu::Gpu;
use klang_buehne::picture::Picture;
use klang_buehne::quality::Quality;
use klang_buehne::scene::{Scene, Setting};
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use shared::Canvas;

const FRAME: f32 = 1.0 / 30.0;
/// 29 December 2026, 00:00 UTC.
const DAY: u64 = 1_798_502_400;
/// Frames before a still: pictures arrive, names fade in.
const SETTLE: u32 = 24;
/// Frames timed per look, after those before.
const WARM: u32 = 30;
const TIMED: u32 = 60;

/// Name, hour UTC, latitude, longitude, height, chosen place's name.
type Look = (&'static str, u64, f32, f32, f32, &'static str);

const LOOKS: [Look; 7] = [
    ("1_kugel", 1170, 24.0, 2.0, 3.0, ""),
    ("2_europa", 1260, 48.5, 10.0, 0.62, ""),
    ("3_ort", 1260, 52.52, 13.405, 0.16, "Berlin"),
    ("4_land", 1260, 50.96, 9.68, 0.3, "in Deutschland"),
    ("5_daemmerung", 300, 30.0, 16.0, 1.5, ""),
    ("6_datumsgrenze", 540, 52.0, 179.0, 1.6, ""),
    ("7_pol", 720, 86.0, 20.0, 1.4, ""),
];

struct Name {
    size: [u32; 2],
    cover: Vec<u8>,
}

struct Trip {
    globe: Globe,
    stage: Stage,
    ear: Ear,
    maps: Vec<(u32, Picture)>,
    names: Vec<Name>,
    words: Vec<String>,
    size: [u32; 2],
    time: f32,
    chosen: Option<usize>,
}

fn read(folder: &Path, name: &str) -> Vec<u8> {
    std::fs::read(folder.join(name)).unwrap_or_else(|why| panic!("{name}: {why}"))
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

fn places(table: &str, names: &[Name]) -> (Vec<Place>, Vec<String>) {
    let mut words = Vec::new();
    let places = table
        .lines()
        .zip(names)
        .map(|(row, name)| {
            let cells: Vec<&str> = row.split('\t').collect();
            words.push(cells[5].to_string());
            let kind = if cells[3] == "0" {
                Kind::Town
            } else {
                Kind::Area
            };
            Place {
                lat: cells[0].parse().expect("a latitude"),
                lon: cells[1].parse().expect("a longitude"),
                stations: cells[2].parse().expect("a count"),
                kind,
                name_shape: name.size[0] as f32 / name.size[1] as f32,
            }
        })
        .collect();
    (places, words)
}

/// A song of 110 beats a minute: the bass on the beat.
fn heard(time: f32) -> Heard {
    let low = (1.0 - (time * 110.0 / 60.0).fract()).powi(2);
    Heard {
        level: 0.55 + 0.2 * (time * 2.3).sin(),
        low,
        mid: 0.5,
        high: 0.3,
        beats: (time * 110.0 / 60.0) as i32,
        bands: [0.4; BANDS],
        running: true,
    }
}

impl Trip {
    fn new(gpu: &Gpu, folder: &Path, size: [u32; 2], quality: Quality) -> Self {
        let names = names(&read(folder, "namen.bin"));
        let table = String::from_utf8(read(folder, "orte.tsv")).expect("text");
        let (places, words) = places(&table, &names);
        let mut globe = Globe::new(places);
        globe.frame(size[0] as f32 / size[1] as f32, 0.0);
        let mut stage = Stage::new(gpu, &globe, quality).unwrap_or_else(|why| panic!("{why}"));
        let maps = Globe::pictures();
        for (id, map) in &maps {
            stage.picture(*id, map.clone()).expect("room");
        }
        Self {
            globe,
            stage,
            ear: Ear::default(),
            maps,
            names,
            words,
            size,
            time: 0.0,
            chosen: None,
        }
    }

    fn turn_to(&mut self, (_, minutes, lat, lon, height, chosen): Look) {
        let time: SystemTime = UNIX_EPOCH + Duration::from_secs(DAY + minutes * 60);
        self.globe.clock(time);
        self.globe.look(Eye { lat, lon, height });
        self.chosen = self.words.iter().position(|w| w == chosen);
    }

    fn step(&mut self) -> Setting {
        self.time += FRAME;
        let heard = heard(self.time);
        self.ear.hear(&heard, FRAME);
        self.globe.choose(self.chosen.map(|place| Chosen {
            place,
            level: 0.6 * heard.low + 0.4 * heard.level,
        }));
        let setting = self.globe.step(FRAME, &self.ear.sound);
        for named in self.globe.named() {
            let name = &self.names[named.place];
            let ink = Picture::ink(name.size[0], name.size[1], &name.cover).expect("a name");
            self.stage.picture(named.id, ink).expect("room");
        }
        for id in self.stage.wanted() {
            if let Some((_, map)) = self.maps.iter().find(|(of, _)| *of == id) {
                self.stage.picture(id, map.clone()).expect("room");
            }
        }
        setting
    }

    /// As `draw`, without bringing the picture back: the card does not wait between frames.
    fn time(&mut self, gpu: &Gpu, canvas: &Canvas, setting: &Setting) {
        let now = Now {
            props: self.globe.props(),
            setting,
            sound: &self.ear.sound,
            time: self.time,
        };
        canvas.shoot(gpu, &mut self.stage, self.globe.view(), &now);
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
}

fn save(path: &Path, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn stills(gpu: &Gpu, trip: &mut Trip, folder: &Path) {
    for look in LOOKS {
        trip.turn_to(look);
        for _ in 0..SETTLE {
            let setting = trip.step();
            trip.draw(gpu, &setting);
        }
        let setting = trip.step();
        let pixels = trip.draw(gpu, &setting);
        save(&folder.join(format!("{}.png", look.0)), trip.size, &pixels);
    }
}

fn cost(gpu: &Gpu, trip: &mut Trip, tier: &str) {
    trip.stage.meter(gpu);
    let canvas = Canvas::new(gpu, trip.size);
    for look in LOOKS {
        trip.turn_to(look);
        let mut times = Vec::new();
        let mut passes = Vec::new();
        for frame in 0..WARM + TIMED {
            let setting = trip.step();
            trip.time(gpu, &canvas, &setting);
            let spent = trip.stage.spent(gpu);
            if frame >= WARM {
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
        println!(
            "{tier} {}: median {middle:.2} ms, 95 % {late:.2} ms; {}",
            look.0,
            parts.join(", ")
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().expect("still or cost").as_str();
    let data = Path::new(args.get(1).expect("the data's folder"));
    let rest = if what == "still" { 3 } else { 2 };
    let number = |i: usize, or: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let size = [number(rest, 1920), number(rest + 1, 1080)];

    let gpu = Gpu::own_metered().expect("a Vulkan driver");
    if what == "still" {
        let mut trip = Trip::new(&gpu, data, size, Quality::HIGH);
        stills(&gpu, &mut trip, Path::new(&args[2]));
        return;
    }
    for (tier, quality) in [("high", Quality::HIGH), ("low", Quality::LOW)] {
        let mut trip = Trip::new(&gpu, data, size, quality);
        cost(&gpu, &mut trip, tier);
    }
}
