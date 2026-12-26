//! Draws the ride into PNG files, without a window: for looking at a scene while building it.
//!
//!   cargo run --release -p klang-buehne --example look -- <folder> [width height] [high|middle|low|plain]

use std::path::Path;

mod shared;

use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;
use klang_buehne::ride::Ride;
use klang_buehne::scene::Scene;
use klang_buehne::stage::{Now, Stage};
use klang_buehne::still::still;
use shared::{LOOKS, Trip};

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
        Some("middle") => Quality::MIDDLE,
        Some("low") => Quality::LOW,
        _ => Quality::HIGH,
    };

    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut stage =
        Stage::new(&gpu, &Ride::default(), quality).unwrap_or_else(|why| panic!("{why}"));
    let mut trip = Trip::new(&mut stage);
    for look in LOOKS {
        let setting = trip.to(&mut stage, look.1);
        let view = trip.ride.view(size[0] as f32 / size[1] as f32);
        let now = Now {
            props: trip.ride.props(),
            setting: &setting,
            sound: &trip.ear.sound,
            time: trip.ride.time(),
        };
        let pixels = still(&gpu, &mut stage, &[view], size, &now).expect("a picture");
        save(
            &Path::new(folder).join(format!("{}.png", look.0)),
            size,
            &pixels[0],
        );
    }
}
