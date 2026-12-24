//! A table to touch, played by a script instead of a hand, into PNG files.
//!
//!   cargo run --release -p klang-buehne --example touch -- <folder>

#[path = "touch/play.rs"]
mod play;
// A headset's hands (`headset.rs`) are not used here.
#[path = "touch/table.rs"]
#[allow(dead_code)]
mod table;

use std::path::Path;

use klang_buehne::gpu::Gpu;
use klang_buehne::quality::Quality;

const SIZE: [u32; 2] = [1280, 720];

fn save(path: &Path, pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("a file");
    let mut png = png::Encoder::new(file, SIZE[0], SIZE[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header().expect("a header");
    png.write_image_data(pixels).expect("a picture");
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let gpu = Gpu::own().expect("a Vulkan driver");
    let mut play = play::Play::new();
    let mut stage = play.stage(&gpu, Quality::HIGH);
    let named: Vec<_> = play
        .cues
        .iter()
        .filter_map(|c| Some((c.at, c.name?)))
        .collect();
    for (at, name) in named {
        let setting = play.until(at);
        let picture = play.picture(&gpu, &mut stage, &setting, SIZE);
        save(&Path::new(&folder).join(format!("{name}.png")), &picture);
    }
}
