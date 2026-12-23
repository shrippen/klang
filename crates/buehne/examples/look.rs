//! Draws the ride into PNG files, without a window: for looking at a scene while building it.
//!
//!   cargo run --release -p klang-buehne --example look -- <folder> [width height] [high|low|plain]

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::picture::Picture;
use klang_buehne::quality::Quality;
use klang_buehne::ride::track::{Line, Stop};
use klang_buehne::ride::world::Kind;
use klang_buehne::ride::{self, Ride};
use klang_buehne::scene::Scene;
use klang_buehne::sound::{BANDS, Ear, Heard};
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;

const FRAME: f32 = 1.0 / 60.0;

fn heard(time: f32) -> Heard {
    let beat = (time * 2.0).fract();
    let low = (1.0 - beat).powi(2);
    let mut bands = [0.0; BANDS];
    for (i, band) in bands.iter_mut().enumerate() {
        let n = i as f32;
        *band = (0.45 + 0.4 * (time * (1.0 + n * 0.21) + n).sin()) * (1.0 - n * 0.012);
    }
    Heard {
        level: 0.6,
        low,
        mid: 0.5 + 0.3 * (time * 1.7).sin(),
        high: (1.0 - (time * 4.0).fract()).powi(3),
        beats: (time * 2.0) as i32,
        bands,
        running: true,
    }
}

/// Light ground with dark bars for writing: stands in for the pictures the player draws.
fn words(width: u32, height: u32, seed: i32) -> Picture {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            // Two lines of "words", each a run of letters and gaps.
            let (column, line) = (x * 24 / width, y * 8 / height);
            let letter = (line == 2 || line == 3 || line == 5)
                && (2..22).contains(&column)
                && (column as i32 * 7 + line as i32 / 4 + seed) % 6 != 0
                && x % (width / 24) > width / 120;
            let ground = if y > height * 7 / 8 {
                [204, 36, 29]
            } else {
                [251, 241, 199]
            };
            let [r, g, b] = if letter { [20, 19, 18] } else { ground };
            pixels.extend([r, g, b, 255]);
        }
    }
    Picture::colour(width, height, &pixels).expect("a picture that fits")
}

fn save(path: &Path, size: [u32; 2], pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().expect("a folder");
    let number = |i: usize, or: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let size = [number(1, 960), number(2, 400)];
    let quality = match args.get(3).map(String::as_str) {
        Some("plain") => Quality::PLAIN,
        Some("low") => Quality::LOW,
        _ => Quality::HIGH,
    };

    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut ride = Ride::default();
    let mut stage = Stage::new(&gpu, &ride, quality).unwrap_or_else(|why| panic!("{why}"));
    let mut ear = Ear::default();
    let kinds = [Kind::City, Kind::Mine, Kind::Hole, Kind::City];
    ride.line = Line {
        stops: (0..4)
            .map(|key| Stop {
                key,
                kind: kinds[key as usize],
            })
            .collect(),
        current: Some(0),
        left: Some(60.0),
        running: true,
        again: false,
        bpm: Some(120.0),
    };

    stage
        .picture(ride::COVER, words(512, 512, 3))
        .expect("room");

    // Seconds of the ride worth a look, and the song heard from then on.
    let looks = [
        ("stadt", 12.0, 0),
        ("grenze", 49.0, 0),
        ("bahnsteig", 60.4, 1),
        ("bergwerk", 75.0, 1),
        ("fahrt", 77.6, 2),
        ("loch", 92.0, 2),
        ("kaverne", 151.5, 1),
    ];
    let mut time = 0.0;
    for (name, until, key) in looks {
        if ride.line.current != Some(key) && name != "bahnsteig" {
            (ride.line.current, ride.line.left) = (Some(key), Some(200.0));
        }
        let mut setting = None;
        while time < until {
            time += FRAME;
            ear.hear(&heard(time), FRAME);
            setting = Some(ride.step(FRAME, &ear.sound));
            ride.line.left = ride.line.left.map(|l| (l - FRAME).max(0.0));
            if let Some((slot, key)) = ride.sign_wanted() {
                stage.picture(slot, words(880, 172, key)).expect("room");
            }
        }
        let setting = setting.expect("time went by");
        let view = ride.view(size[0] as f32 / size[1] as f32);
        let now = Now {
            props: ride.props(),
            setting: &setting,
            sound: &ear.sound,
            time: ride.time(),
        };
        let pixels = still(&gpu, &mut stage, &[view], size, &now).expect("a picture");
        save(
            &Path::new(folder).join(format!("{name}.png")),
            size,
            &pixels[0],
        );
    }
}
